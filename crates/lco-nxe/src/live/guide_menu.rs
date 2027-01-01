//! The guide's lists (`GuideMenu`, Theme API 1.21): `Actions.main` and `Actions.power` sorted into the guide's tabs, the
//! names of the tabs and their empty texts, written again whenever one of them or the profile's name or the library's
//! title is written. The sort is `lco_core::guide_menu`; the theme only draws the lists and keeps its cursor.
//! SPDX-License-Identifier: GPL-3.0-only
use super::*;
use lco_core::guide_menu::{self as menu, CardRow, Fact, Slot};
use lco_core::hot as hs;
use slint::Model;

/// What was last written to each `GuideMenu` property, so that a list that did not change is not written again
/// (the theme keeps its cursor on a row when the list under it changes; a write of the same rows is no change).
#[derive(Default)]
pub(super) struct GuideMenu {
    last: RefCell<BTreeMap<&'static str, String>>,
    /// the small menu that is open, of those [`menu::opens`] knows ("" for none)
    open: Cell<&'static str>,
}

/// What the sort needs to know of the rows `l`.
struct Words(Vec<(String, String, String, bool)>);

impl Words {
    fn of(l: &[Value]) -> Words {
        let word = |r: &Value, f: &str| text(&field(r, f));
        Words(
            l.iter()
                .map(|r| {
                    let quit = field(r, "quit") == b(true);
                    (word(r, "id"), word(r, "group"), word(r, "hint"), quit)
                })
                .collect(),
        )
    }

    fn facts(&self) -> Vec<Fact<'_>> {
        self.0
            .iter()
            .map(|(id, group, hint, quit)| Fact {
                id,
                group,
                hint,
                quit: *quit,
            })
            .collect()
    }
}

fn items(v: &Value) -> Vec<Value> {
    match v {
        Value::Model(m) => m.iter().collect(),
        _ => Vec::new(),
    }
}

/// Is this layer a game's menu?
fn game_menu(layer: &(String, String)) -> bool {
    layer.0 == "context-menu"
        && !layer.1.starts_with("category:")
        && !layer.1.starts_with(friends::MENU)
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

    /// The row of a place.
    fn guide_menu_row(&self, slot: Slot, main: &[Value], power: &[Value]) -> Value {
        let own = |id: &str, label: &str, group: &str| {
            self.made(
                "action",
                &[
                    ("id", s(id)),
                    ("label", s(label)),
                    ("group", s(group)),
                    ("enabled", b(true)),
                ],
            )
        };
        let row = match slot {
            Slot::Main(i) => main[i].clone(),
            Slot::Power(i) => power[i].clone(),
            Slot::Quick => own(menu::QUICK, &menu::quick_label(), "quick"),
            Slot::PowerMenu => {
                let row = own(menu::POWER_MENU, &menu::power_label(), hs::MENU_GROUP);
                with(&row, &[("has-submenu", b(true))])
            }
            // 1.35: a hot row is the host's own (`hot.rs`); a place that is gone since the sort is an empty row
            Slot::HotPlayer(_) | Slot::HotSystem(_) => self
                .hot_row(slot)
                .unwrap_or_else(|| self.made("action", &[])),
        };
        self.guide_row(&row)
    }

    /// A row of the guide as the theme draws it, in a tab and in a small menu: with its sign, the icon blank where the guide
    /// shows a place of the app without one, and called what the theme calls it (1.53, `[guide.names]`).
    fn guide_row(&self, row: &Value) -> Value {
        let id = text(&field(row, "id"));
        let mut own = vec![("sign", s(menu::sign(&id)))];
        if let Some(name) = self.wishes.name(&id) {
            own.push(("label", s(&name)));
        }
        if menu::blank_icon(&text(&field(row, "group")), &id, &text(&field(row, "hint"))) {
            own.push(("icon", s("")));
        }
        with(row, &own)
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

    /// The rows of the small menu `id` of the guide, as they are now; none: there is nothing to open.
    fn own_rows(&self, id: &str) -> Vec<Value> {
        let rows: Vec<Value> = match id {
            hs::LEVELS => self.hot_levels(),
            menu::POWER_MENU => {
                let power = items(&self.get("Actions", "power"));
                menu::power_menu(&Words::of(&power).facts(), false)
                    .into_iter()
                    .map(|i| power[i].clone())
                    .collect()
            }
            hs::CARD => self
                .foot_rows()
                .iter()
                .map(|r| match r {
                    CardRow::Hot(r) => self.hot_action(r, true),
                    CardRow::Do(id, label) => self.act(id, label, ""),
                })
                .collect(),
            _ => Vec::new(),
        };
        rows.iter()
            .filter(|r| self.wishes.has(&text(&field(r, "id"))))
            .map(|r| self.guide_row(r))
            .collect()
    }

    /// `GuideMenu.menu-id` and `menu-items` (1.39): the small menu of a row. `share` are the lengths of Save gameplay
    /// while they are open; else the menu the guide itself has open is looked at ([`menu::opens`]). "More options" of a game's
    /// menu comes before both, since that menu lies over the guide. The only place that writes the two.
    pub(super) fn small_menu(&self, share: Option<Vec<Value>>) {
        let more = self.more_menu();
        let own = self.own_rows(self.guide_menu.open.get());
        if own.is_empty() {
            // what was in it is gone: it does not come back by itself
            self.guide_menu.open.set("");
        }
        let id = menu::menu_id(more.is_some(), share.is_some(), self.guide_menu.open.get());
        let items = more.or(share).unwrap_or(own);
        self.guide_menu_put("menu-items", rows(items));
        self.guide_menu_put("menu-id", s(id));
        if id.is_empty() {
            self.menu_stick_rest();
        }
    }

    /// A on what opens a small menu of the guide (1.39: "Volume and brightness"; 1.53: "Power" and the card at the foot): it
    /// opens, or closes again. False: `id` is none of them.
    pub(super) fn guide_menu_press(self: &Rc<Live>, id: &str) -> bool {
        let Some(id) = menu::opens(id) else {
            return false;
        };
        let open = self.guide_menu.open.get() != id && !self.own_rows(id).is_empty();
        if open {
            // one small menu at a time
            self.guide_menu_close();
        }
        if !self.theme_said() {
            self.accept();
        }
        self.guide_menu.open.set(if open { id } else { "" });
        self.guide_menu();
        true
    }

    /// `Actions.invoke(id, ..)` is about to be done: when `id` stands in the open small menu of the guide the menu closes
    /// (it stays for a value that is changed where it stands). For a row of the card's menu: the game it is about.
    pub(super) fn guide_menu_ran(&self, id: &str) -> Option<String> {
        let open = self.guide_menu.open.get();
        if open.is_empty() || hs::is_hot(id) || menu::opens(id).is_some() {
            return None;
        }
        let there = |r: &Value| text(&field(r, "id")) == id;
        if !self.own_rows(open).iter().any(there) {
            return None;
        }
        let about = (open == hs::CARD).then(|| self.foot_key());
        self.guide_menu_close();
        about.flatten()
    }

    /// The layers changed: a small menu does not outlive the guide it belongs to.
    pub(super) fn guide_menu_gate(&self) {
        let up = self.layers.borrow().iter().any(|l| l.0 == "main-menu");
        if !up && !self.guide_menu.open.get().is_empty() {
            self.guide_menu_close();
        }
    }

    /// The card at the foot is another game's now: what was open is not about that one.
    pub(super) fn foot_other(&self) {
        if self.guide_menu.open.get() == hs::CARD {
            self.guide_menu_close();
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
        if !self.guide_menu.open.replace("").is_empty() {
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
        let (mt, pt) = (Words::of(&main), Words::of(&power));
        // the console's guide has Quick launch and keeps every row; 1.35: with the hot rows (above Settings; the game's volume
        // after the game's own rows)
        let l = menu::arrange(
            &mt.facts(),
            &pt.facts(),
            false,
            &self.hot_rows(),
            &self.wishes,
        );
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
#[path = "guide_menu_tests.rs"]
mod tests;
