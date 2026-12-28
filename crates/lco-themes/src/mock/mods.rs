//! The mock data of the `ModList` global (theme API 1.38) and of the Mods menu, `ModsMenu` (1.40): the mods of one game, three with a place in the order (one of
//! them off) and three without, so a theme author sees the rows, the words and a mod with a note in `lco-theme dev`.

use super::*;

impl MockApp {
    fn mod_item(&self, name: &str, version: &str, detail: &str, on: bool, place: u32) -> Value {
        let order = match place {
            0 => "The order does not matter for this mod".to_string(),
            p => format!("Place {p} of 3 in the order"),
        };
        self.sc("ModItem")
            .set("id", name)
            .set("name", name)
            .set("version", version)
            .set("detail", detail)
            .set("on", on)
            .set("movable", place > 0)
            .set("order-text", order.as_str())
            .set(
                "note",
                if name == "Equipment-EX" {
                    "Needs Cyber Engine Tweaks"
                } else {
                    ""
                },
            )
            .build()
    }

    /// Set every member of the `ModList` global (once per instance, called by `populate`).
    pub(super) fn populate_mod_list(&self, inst: &ComponentInstance) {
        let sg = |p: &str, v: Value| self.set(inst, "ModList", p, v);
        let items = vec![
            self.mod_item("Night City textures", "2.1", "Archive mod", true, 1),
            self.mod_item("Better roads", "1.0.3", "Archive mod", true, 2),
            self.mod_item("Quiet radio", "0.9", "Archive mod", false, 3),
            self.mod_item("Cyber Engine Tweaks", "1.39.2", "Loader", true, 0),
            self.mod_item("Equipment-EX", "1.3.0", "Archive and script mod", true, 0),
            self.mod_item("Windows runtime files", "14.52", "Loader", true, 0),
        ];
        sg("state", s("ok"));
        sg("state-text", s(""));
        sg("title", s("Cyberpunk 2077 mods"));
        sg("summary-line", s("6 mods, 5 on"));
        sg("notice", s(""));
        sg("items", ApiSchema::model(items));
        sg("cursor", Value::Number(1.0));
        sg("position-text", s("2 of 6"));
        sg("moving", b(false));
        sg("busy", b(false));
        sg("busy-text", s(""));
        sg("progress", Value::Number(-1.0));
        sg("act-text", s("Turn off"));
        sg("move-text", s("Change the order"));
        sg("more-text", s("Delete and more"));
        sg("add-text", s("Find mods"));
    }

    /// Set every member of the `ModsMenu` global (once per instance, called by `populate`): Manage, Installed in front.
    pub(super) fn populate_mods_menu(&self, inst: &ComponentInstance) {
        let sg = |p: &str, v: Value| self.set(inst, "ModsMenu", p, v);
        let names = |l: &[&str]| ApiSchema::model(l.iter().map(|t| s(t)).collect());
        let row = |name: &str, version: &str, on: bool| {
            self.sc("ModsRow")
                .set("id", name)
                .set("name", name)
                .set("value", version)
                .set("number", "")
                .set("switched", if on { 2 } else { 1 })
                .set("progress", -1.0)
                .build()
        };
        let fact = |label: &str, value: &str| self.nexus_fact(label, value);
        sg("tabbed", b(true));
        sg("tabs", names(&["Browse", "Manage"]));
        sg("tab", Value::Number(1.0));
        sg("sub-tabs", names(&["Installed", "Load order", "Downloads"]));
        sg("sub-tab", Value::Number(0.0));
        sg("title", s("Cyberpunk 2077 mods"));
        sg("locked", b(false));
        sg("state", s("ok"));
        sg("state-text", s(""));
        sg("count-text", s("4 mods, 3 on"));
        sg(
            "items",
            ApiSchema::model(vec![
                row("Night City textures", "2.1", true),
                row("Better roads", "1.0.3", true),
                row("Quiet radio", "0.9", false),
                row("Cyber Engine Tweaks", "1.39.2", true),
            ]),
        );
        sg("cursor", Value::Number(1.0));
        sg("position-text", s("2 of 4"));
        sg("head", s("Better roads"));
        sg(
            "facts",
            ApiSchema::model(vec![
                fact("State", "On"),
                fact("Version", "1.0.3"),
                fact("Kind", "Archive mod"),
                fact("Place in the order", "2 of 3"),
            ]),
        );
        sg("note", s(""));
        sg("foot", s(""));
        sg("progress", Value::Number(-1.0));
        sg("percent-text", s(""));
        sg("left-text", s(""));
        sg("right-text", s(""));
        sg("notice", s(""));
        sg("busy", b(false));
        sg("busy-text", s(""));
        sg("busy-progress", Value::Number(-1.0));
        sg("act-text", s("Turn off"));
        sg("x-text", s(""));
        sg("y-text", s(""));
        sg("start-text", s("Delete and more"));
    }
}
