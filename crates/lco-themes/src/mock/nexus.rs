//! The mock data of the `Nexus` global (theme API 1.31): the Browse page of one game with a search's results, the mod in
//! front with its picture, the Mod page's words and facts and the Files page's rows, so a theme author sees every member
//! in `lco-theme dev`. The pictures are flat tiles: the real ones come from the site.

use super::*;

impl MockApp {
    #[allow(clippy::too_many_arguments)]
    fn nexus_mod(
        &self,
        id: &str,
        game_id: &str,
        name: &str,
        by: &str,
        summary: &str,
        category: &str,
        version: &str,
        texts: [&str; 4],
        adult: bool,
        art: bool,
    ) -> Value {
        let [stats, size, when, side] = texts;
        self.sc("NexusMod")
            .set("id", id)
            .set("game-id", game_id)
            .set("name", name)
            .set("by", by)
            .set("summary", summary)
            .set("category", category)
            .set("version", version)
            .set("stats-text", stats)
            .set("size-text", size)
            .set("when-text", when)
            .set("side-text", side)
            .set("adult", adult)
            .set("art", px(if art { 3 } else { 0 }, 240, 135))
            .set("has-art", art)
            .set(
                "initial",
                name.chars()
                    .next()
                    .map(|c| c.to_string())
                    .unwrap_or_default(),
            )
            .set("tile-generated", !art)
            .build()
    }

    #[allow(clippy::too_many_arguments)]
    fn nexus_file(
        &self,
        kind: &str,
        id: &str,
        name: &str,
        version: &str,
        category: &str,
        texts: [&str; 5],
        primary: bool,
        state: &str,
    ) -> Value {
        let [size, when, detail, side, number] = texts;
        self.sc("NexusFile")
            .set("kind", kind)
            .set("id", id)
            .set("name", name)
            .set("version", version)
            .set("category", category)
            .set("size-text", size)
            .set("when-text", when)
            .set("detail", detail)
            .set("side-text", side)
            .set("number-text", number)
            .set("primary", primary)
            .set("state", state)
            .build()
    }

    pub(super) fn nexus_fact(&self, label: &str, value: &str) -> Value {
        self.sc("NexusFact")
            .set("label", label)
            .set("value", value)
            .build()
    }

    /// Set every member of the `Nexus` global (once per instance, called by `populate`).
    pub(super) fn populate_nexus(&self, inst: &ComponentInstance) {
        let sg = |p: &str, v: Value| self.set(inst, "Nexus", p, v);
        sg("available", b(true));
        sg("state", s("ok"));
        sg("state-text", s(""));
        sg("page", s("browse"));
        sg("title", s("Mods for Cyberpunk 2077"));
        sg("subtitle", s("Nexus Mods \u{b7} cyberpunk2077"));
        sg("account-line", s("Signed in as someone \u{b7} Premium"));
        sg("signed-in", b(true));
        sg("premium", b(true));
        sg("game-domain", s("cyberpunk2077"));
        sg("game-name", s("Cyberpunk 2077"));
        sg(
            "tabs",
            ApiSchema::model(
                ["Trending", "Latest", "Updated", "Endorsed", "Search"]
                    .iter()
                    .map(|t| s(t))
                    .collect(),
            ),
        );
        sg("tab", n(4.0));
        sg("query", s("cyber engine"));
        sg("sort-text", s("Most downloaded first"));
        sg(
            "mods",
            ApiSchema::model(vec![
                self.nexus_mod(
                    "14315125997675",
                    "107",
                    "Cyber Engine Tweaks",
                    "by yamashi",
                    "Scripting framework for modders and quality of life fixes.",
                    "Modders Resources",
                    "1.39.2",
                    [
                        "254k endorsements \u{b7} 21M downloads",
                        "33 MB",
                        "updated 5 days ago",
                        "21M downloads",
                    ],
                    false,
                    true,
                ),
                self.nexus_mod(
                    "14315125997800",
                    "3519",
                    "Cyberpunk 2077 HD Reworked Project",
                    "by Halk Hogan",
                    "The most popular graphics mod: textures of the whole city remade in high quality.",
                    "Visuals and Graphics",
                    "2.0",
                    [
                        "41k endorsements \u{b7} 2.1M downloads",
                        "1.2 GB",
                        "updated 3 weeks ago",
                        "2.1M downloads",
                    ],
                    false,
                    true,
                ),
                self.nexus_mod(
                    "14315125997900",
                    "4056",
                    "Cyber Vehicle Overhaul",
                    "by Lucas Fertl",
                    "Every vehicle rebalanced: speed, handling, brakes and the feel of the road.",
                    "Vehicles",
                    "5.5",
                    [
                        "8.6k endorsements \u{b7} 420k downloads",
                        "52 KB",
                        "updated 2 months ago",
                        "420k downloads",
                    ],
                    false,
                    false,
                ),
            ]),
        );
        sg("cursor", n(0.0));
        sg("position-text", s("1 of 7"));
        sg("count-text", s("7 found"));
        sg("loading-more", b(false));
        sg("empty-text", s(""));
        sg(
            "mod",
            self.nexus_mod(
                "14315125997675",
                "107",
                "Cyber Engine Tweaks",
                "by yamashi",
                "Scripting framework for modders and quality of life fixes.",
                "Modders Resources",
                "1.39.2",
                [
                    "254k endorsements \u{b7} 21M downloads",
                    "33 MB",
                    "updated 5 days ago",
                    "21M downloads",
                ],
                false,
                true,
            ),
        );
        sg("mod-art", Value::Image(px(3, 640, 360)));
        sg("mod-has-art", b(true));
        sg(
            "mod-text",
            s(
                "Cyber Engine Tweaks is a framework giving modders a way to script mods using Lua with access to all the internal scripting features. It also adds a console, a set of fixes and quality of life settings.\n\nPlease read the wiki before installing. Requires the latest game version.",
            ),
        );
        sg(
            "mod-facts",
            ApiSchema::model(vec![
                self.nexus_fact("Category", "Modders Resources"),
                self.nexus_fact("Version", "1.39.2"),
                self.nexus_fact("By", "yamashi"),
                self.nexus_fact("Uploaded", "5 years ago"),
                self.nexus_fact("Updated", "5 days ago"),
                self.nexus_fact("Endorsements", "254,141"),
                self.nexus_fact("Downloads", "21,275,306"),
            ]),
        );
        sg(
            "mod-tags",
            s("English \u{b7} Modder's Resource \u{b7} Utilities for Modders"),
        );
        sg("mod-note", s(""));
        sg(
            "files",
            ApiSchema::model(vec![
                self.nexus_file(
                    "head",
                    "",
                    "Main files",
                    "",
                    "",
                    ["", "", "", "", "1"],
                    false,
                    "",
                ),
                self.nexus_file(
                    "file",
                    "192275",
                    "CET-1.39.2.zip",
                    "1.39.2",
                    "Main",
                    [
                        "33 MB",
                        "uploaded 5 days ago",
                        "Main build. Unpack into the game folder (bin/x64).",
                        "33 MB \u{b7} 5 days ago",
                        "",
                    ],
                    true,
                    "",
                ),
                self.nexus_file(
                    "head",
                    "",
                    "Optional files",
                    "",
                    "",
                    ["", "", "", "", "1"],
                    false,
                    "",
                ),
                self.nexus_file(
                    "file",
                    "192276",
                    "CET-1.39.2-symbols.zip",
                    "1.39.2",
                    "Optional",
                    [
                        "11 MB",
                        "uploaded 5 days ago",
                        "For crash reports only.",
                        "queued",
                        "",
                    ],
                    false,
                    "queued",
                ),
                self.nexus_file(
                    "head",
                    "",
                    "Old versions",
                    "",
                    "",
                    ["", "", "", "", "1"],
                    false,
                    "",
                ),
                self.nexus_file(
                    "file",
                    "192100",
                    "CET-1.39.1.zip",
                    "1.39.1",
                    "Old version",
                    [
                        "33 MB",
                        "uploaded 7 weeks ago",
                        "",
                        "33 MB \u{b7} 7 weeks ago",
                        "",
                    ],
                    false,
                    "",
                ),
            ]),
        );
        sg("file-cursor", n(1.0));
        sg("file-position-text", s("1 of 3"));
        sg(
            "files-note",
            s("Premium: downloads start here and show on the Downloads page."),
        );
        sg("act-text", s("Open"));
        sg("x-text", s("Search"));
        sg("y-text", s("Sort"));
        sg("start-text", s("Options"));
        sg("adult-text", s("Adult mods hidden"));
        sg("key-text", s("Key entered"));
        sg("endorse-text", s("Endorse"));
    }
}
