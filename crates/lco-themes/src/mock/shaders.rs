//! The mock data of the `Shaders` global (theme API 1.23, SCSKiller): the Games tab with every kind of row and a game's
//! whole detail, a queue with one game compiling, waiting and finished ones, the Settings row and the System blade in
//! its working state, so a theme author sees every part of the page in `lco-theme dev`.

use super::*;

impl MockApp {
    fn shader_switch(&self, id: &str, label: &str, value: &str, detail: &str) -> Value {
        self.sc("ShaderSwitch")
            .set("id", id)
            .set("label", label)
            .set("value", value)
            .set("detail", detail)
            .set("enabled", true)
            .build()
    }
    fn shader_card(&self, label: &str, value: &str, note: &str) -> Value {
        self.sc("ShaderCard")
            .set("label", label)
            .set("value", value)
            .set("note", note)
            .build()
    }
    fn shader_job(&self, id: &str, name: &str, number: &str, side: &str, state: &str) -> Value {
        self.sc("ShaderJob")
            .set("id", id)
            .set("name", name)
            .set("art", px(4, 36, 36))
            .set("has-art", true)
            .set("initial", name.chars().next().unwrap_or('?').to_string())
            .set("tile-generated", false)
            .set("number-text", number)
            .set("side-text", side)
            .set("state", state)
            .build()
    }

    /// Set every member of the `Shaders` global (once per instance, called by `populate`).
    pub(super) fn populate_shaders(&self, inst: &ComponentInstance) {
        let sg = |p: &str, v: Value| self.set(inst, "Shaders", p, v);
        let row = |kind: &str, id: &str, name: &str, side: &str, state: &str, dim: bool| {
            self.sc("ShaderRow")
                .set("kind", kind)
                .set("id", id)
                .set("name", name)
                .set("side-text", side)
                .set("state", state)
                .set("art", px(4, 36, 36))
                .set("has-art", kind == "game")
                .set("initial", name.chars().next().unwrap_or('?').to_string())
                .set("tile-generated", false)
                .set("dim", dim)
                .build()
        };
        let words = |a: &[&str]| ApiSchema::model(a.iter().map(|t| s(t)).collect());
        sg("available", b(true));
        sg("state", s("ok"));
        sg("state-text", s(""));
        sg(
            "gpu-line",
            s("RTX 5070 Ti \u{b7} driver 620.85.02 \u{b7} 8.5 GB compiled"),
        );
        sg("tab", n(0.0));
        sg("tabs", words(&["Games", "Queue", "Settings"]));
        sg(
            "rows",
            ApiSchema::model(vec![
                row("head", "", "TO COMPILE", "2", "", false),
                row(
                    "game",
                    "steam:1",
                    "DOOM Eternal",
                    "driver changed",
                    "stale",
                    false,
                ),
                row(
                    "game",
                    "steam:2",
                    "Resident Evil Requiem",
                    "more to compile",
                    "stale",
                    false,
                ),
                row("head", "", "WARMED", "1", "", false),
                row("game", "steam:3", "Cyberpunk 2077", "ready", "warm", false),
                row("head", "", "NEEDS A RECORDING", "1", "", false),
                row(
                    "game",
                    "steam:4",
                    "Monster Hunter Wilds",
                    "needs a recording",
                    "record",
                    false,
                ),
                row("head", "", "CAN'T COMPILE", "1", "", false),
                row(
                    "game",
                    "steam:5",
                    "Some Online Game",
                    "anti-cheat",
                    "blocked",
                    true,
                ),
            ]),
        );
        sg("cursor", n(1.0));
        sg("position-text", s("1 of 5"));
        sg("empty-text", s(""));
        sg("has-detail", b(true));
        sg("detail-name", s("DOOM Eternal"));
        sg("detail-art", px(4, 36, 36).into());
        sg("detail-has-art", b(true));
        sg("detail-initial", s("D"));
        sg("detail-tile-generated", b(false));
        sg(
            "detail-lines",
            words(&[
                "Steam \u{b7} id Tech 7 \u{b7} Vulkan",
                "Compiled Dec 2 for driver 615.78.08",
            ]),
        );
        sg(
            "detail-chips",
            ApiSchema::model(vec![
                self.sc("ShaderChip")
                    .set("text", "Stutters without it")
                    .set("warn", true)
                    .build(),
                self.sc("ShaderChip")
                    .set("text", "Denuvo")
                    .set("warn", false)
                    .build(),
            ]),
        );
        sg(
            "detail-cards",
            ApiSchema::model(vec![
                self.shader_card("Shaders", "3,214", "in its files"),
                self.shader_card("Pipelines", "9,018", "compiled in 2 min"),
                self.shader_card("On disk", "212 MB", "driver cache"),
                self.shader_card("Last play", "98%", "from the cache"),
            ]),
        );
        sg(
            "detail-text",
            s("The driver changed since this game was compiled, so it starts with an empty cache."),
        );
        sg("detail-note", s("The driver refused 12 pipelines."));
        sg(
            "detail-switches",
            ApiSchema::model(vec![
                self.shader_switch("record", "Record while I play", "On", ""),
                self.shader_switch("shared", "Shared shader hashes", "Follow settings", "off"),
            ]),
        );
        sg("can-play", b(true));
        sg("play-text", s("Play"));
        sg("compile-text", s("Compile again"));
        sg("has-now", b(true));
        sg("now-head", s("NOW COMPILING"));
        sg("now-count", s("1 of 3"));
        sg("now-name", s("Resident Evil Requiem"));
        sg("now-art", px(4, 36, 36).into());
        sg("now-has-art", b(true));
        sg("now-initial", s("R"));
        sg("now-tile-generated", b(false));
        sg("now-progress", n(0.41));
        sg("now-percent-text", s("41%"));
        sg("now-left-text", s("about 2 min left"));
        sg(
            "now-cards",
            ApiSchema::model(vec![
                self.shader_card("Pipelines", "1,240 of 3,000", "this time"),
                self.shader_card("When done", "about 410 MB on disk", ""),
                self.shader_card("Speed", "22 a second", ""),
                self.shader_card("Refused", "3", "by the driver"),
            ]),
        );
        sg("now-note", s("Keep the game closed while it compiles."));
        sg("paused", b(false));
        sg("waiting-head", s("WAITING"));
        sg("waiting-count", s("2"));
        sg(
            "waiting",
            ApiSchema::model(vec![
                self.shader_job("steam:1", "DOOM Eternal", "2", "under a minute", "waiting"),
                self.shader_job(
                    "steam:4",
                    "Monster Hunter Wilds",
                    "3",
                    "planned first",
                    "first",
                ),
            ]),
        );
        sg("done-head", s("DONE TODAY"));
        sg("done-count", s("1"));
        sg(
            "done",
            ApiSchema::model(vec![self.shader_job(
                "steam:3",
                "Cyberpunk 2077",
                "",
                "49 s \u{b7} 212 MB",
                "done",
            )]),
        );
        sg(
            "queue-note",
            s(
                "\u{2018}Planned first\u{2019}: SCSKiller works out these pipelines before it can say how long they take.",
            ),
        );
        sg("queue-empty-text", s(""));
        sg("move-text", s("Compile next"));
        sg("pause-text", s("Pause"));
        sg("remove-text", s("Remove"));
        sg(
            "settings",
            ApiSchema::model(vec![self.shader_switch(
                "driver",
                "After a graphics driver update",
                "Ask me",
                "",
            )]),
        );
        sg(
            "version-line",
            s("SCSKiller 1.4.10 \u{b7} /usr/bin/scskiller"),
        );
        sg("blade-line", s("Compiling Resident Evil Requiem"));
        sg("blade-progress", n(0.41));
        sg("blade-alert", b(false));
        sg("blade-count", n(0.0));
        sg(
            "blade-detail",
            s("41% \u{b7} about 2 min left \u{b7} then 2 more"),
        );
        // 1.28: the game page (closed in the mock: open it with `game-open` to draw it)
        let seg = |share: f64, tone: &str, label: &str| {
            self.sc("ShaderSegment")
                .set("share", share)
                .set("tone", tone)
                .set("label", label)
                .build()
        };
        let mark = |at: f64, y: f64, kind: &str, width: f64| {
            self.sc("ShaderMark")
                .set("at", at)
                .set("y", y)
                .set("kind", kind)
                .set("width", width)
                .build()
        };
        let tick =
            |at: f64, text: &str| self.sc("FrameTick").set("at", at).set("text", text).build();
        sg("game-open", b(false));
        sg("game-tabs", words(&["Overview", "Last play", "Settings"]));
        sg("game-tab", n(0.0));
        sg("game-cursor", n(0.0));
        sg(
            "game-verdict",
            s(
                "Ready to play \u{b7} compiled for your driver. Nothing stuttered last time you played.",
            ),
        );
        sg("game-verdict-tone", s("good"));
        sg("game-progress", n(-1.0));
        sg("game-ring", n(0.96));
        sg("game-ring-text", s("96%"));
        sg("game-ring-note", s("covered"));
        sg(
            "game-cards",
            ApiSchema::model(vec![
                self.shader_card("Compile time", "2 s", "last compile, Dec 18"),
                self.shader_card("On disk", "377 MB", "driver cache"),
                self.shader_card("Shaders", "30,018", "64,832 pipelines"),
            ]),
        );
        sg("game-play-head", s("LAST TIME YOU PLAYED"));
        sg("game-play-side", s("4 min"));
        sg(
            "game-play-segments",
            ApiSchema::model(vec![
                seg(0.93, "good", "491 from the cache"),
                seg(0.03, "warn", "17 compiled as you played"),
            ]),
        );
        sg("game-play-text", s(""));
        sg(
            "game-note",
            s(
                "SCSKiller hasn\u{2019}t seen how the game sets the rest up yet. Keep playing with recording on: what it sees goes into the next compile.",
            ),
        );
        sg("game-actions-head", s("WHAT YOU CAN DO"));
        sg(
            "game-actions",
            ApiSchema::model(vec![
                self.shader_switch("compile", "Compile again", "about 2 s", ""),
                self.shader_switch("compile-rt", "Compile ray tracing only", "", ""),
                self.shader_switch("clear-cache", "Clear shader cache", "377 MB", ""),
                self.shader_switch("clear-recording", "Clear recording", "628 KB", ""),
            ]),
        );
        sg(
            "game-help",
            s(
                "Compiles this game\u{2019}s shaders into the driver cache again. Nothing new is waiting, so it takes about 2 s.",
            ),
        );
        sg("game-facts-head", s("WHERE THE SHADERS COME FROM"));
        sg(
            "game-facts",
            ApiSchema::model(vec![
                self.shader_card(
                    "In the game\u{2019}s files",
                    "30,018 shaders",
                    "64,832 pipelines",
                ),
                self.shader_card("Your play recordings", "690", ""),
            ]),
        );
        sg("game-last-head", s("LAST TIME YOU PLAYED"));
        sg("game-last-side", s("4 min"));
        sg(
            "game-last-text",
            s("4 min: no stutters from shader compiles, 5 other hitches, 1% low 22 fps."),
        );
        sg(
            "game-chart",
            s("M 0 200 L 250 190 L 500 210 L 750 195 L 1000 200"),
        );
        sg(
            "game-chart-area",
            s("M 0 200 L 250 190 L 500 210 L 750 195 L 1000 200 L 1000 240 L 0 240 Z"),
        );
        sg(
            "game-chart-x",
            ApiSchema::model(vec![tick(0.0, "0"), tick(1.0, "4 min")]),
        );
        sg("game-chart-y", ApiSchema::model(vec![tick(0.2, "50 ms")]));
        sg(
            "game-chart-marks",
            ApiSchema::model(vec![
                mark(0.02, 0.0, "loading", 0.03),
                mark(0.2, 0.9, "hitch", 0.0),
                mark(0.6, 0.5, "compile", 0.0),
            ]),
        );
        sg(
            "game-chart-keys",
            ApiSchema::model(vec![
                seg(0.0, "warn", "shader compile"),
                seg(0.0, "hitch", "other hitch"),
                seg(0.0, "plain", "loading"),
            ]),
        );
        sg("game-chart-note", s(""));
        sg(
            "game-last-cards",
            ApiSchema::model(vec![
                self.shader_card("From the cache", "491", "96% of what it asked for"),
                self.shader_card("Compiled while playing", "17", "none slower than 6 ms"),
                self.shader_card(
                    "While loading",
                    "3 slow frames",
                    "0 shaders compiled at start",
                ),
                self.shader_card("1% low", "22 fps", "average 48 fps"),
            ]),
        );
        sg("game-sessions-head", s("EARLIER SESSIONS"));
        sg("game-sessions-side", s("3 kept"));
        sg(
            "game-sessions",
            words(&[
                "Dec 18, 2:00 AM \u{b7} 4 min \u{b7} no stutter",
                "Dec 17, 9:08 PM \u{b7} 3 min \u{b7} no stutter",
                "Dec 17, 8:58 PM \u{b7} 2 min \u{b7} 1 stutter",
            ]),
        );
        sg("game-session", n(0.0));
        sg("game-settings-head", s("SETTINGS FOR THIS GAME"));
        sg(
            "game-settings",
            ApiSchema::model(vec![
                self.shader_switch("record", "Record while I play", "On", ""),
                self.shader_switch("shared", "Shared shader hashes", "Follows Settings", ""),
                self.shader_switch("alongside", "Record alongside a mod", "Off", ""),
            ]),
        );
        sg(
            "game-settings-note",
            s(
                "Up and Down choose a row, A changes it. Rows marked \u{201c}Follows Settings\u{201d} take the value from SCSKiller\u{2019}s own settings.",
            ),
        );
        sg("game-settings-title", s("RECORD WHILE I PLAY"));
        sg(
            "game-settings-text",
            s(
                "Adds a small d3d12.dll next to the game to catch anything the plan missed and time each frame, so the Last play tab can show what stuttered. Remove it any time.",
            ),
        );
        sg("game-record-head", s("THE RECORDING"));
        sg(
            "game-record-facts",
            ApiSchema::model(vec![
                self.shader_card("Size", "628 KB", ""),
                self.shader_card("Pipelines recorded", "690", ""),
            ]),
        );
        sg("game-last-compile-head", s("LAST COMPILE"));
        sg(
            "game-last-compile-text",
            s(
                "Compiled Dec 18 in 2 s for driver 620.85.02. Nothing failed. It uses 377 MB of disk space.",
            ),
        );
    }
}
