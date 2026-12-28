//! The mock data of the `Downloads` global (theme API 1.30): a queue with one download running, one paused, one
//! waiting, a finished one and a failed one under their section heads, the running one in front, so a theme author
//! sees every state of the page in `lco-theme dev`.

use super::*;

impl MockApp {
    fn download_item(
        &self,
        id: &str,
        state: &str,
        name: &str,
        detail: &str,
        progress: f32,
        texts: [&str; 6],
        error: &str,
        number: &str,
    ) -> Value {
        let [percent, size, speed, left, side, initial] = texts;
        self.sc("DownloadItem")
            .set("id", id)
            .set("state", state)
            .set("name", name)
            .set("detail", detail)
            .set("progress", progress)
            .set("percent-text", percent)
            .set("size-text", size)
            .set("speed-text", speed)
            .set("left-text", left)
            .set("side-text", side)
            .set("error", error)
            .set("number-text", number)
            .set("art", px(4, 36, 36))
            .set("has-art", state != "head" && state != "failed")
            .set("initial", initial)
            .set("tile-generated", false)
            .build()
    }

    /// Set every member of the `Downloads` global (once per instance, called by `populate`).
    pub(super) fn populate_downloads(&self, inst: &ComponentInstance) {
        let sg = |p: &str, v: Value| self.set(inst, "Downloads", p, v);
        let head = |name: &str, count: &str| {
            self.download_item(
                "",
                "head",
                name,
                "",
                -1.0,
                ["", "", "", "", count, ""],
                "",
                "",
            )
        };
        sg("available", b(true));
        sg("state", s("ok"));
        sg("state-text", s(""));
        sg("engine-line", s("aria2 1.37.0"));
        sg(
            "items",
            ApiSchema::model(vec![
                head("DOWNLOADING", "2"),
                self.download_item(
                    "a1b2c3d4e5f60718",
                    "active",
                    "Cyberpunk 2077 HD Reworked Project",
                    "Nexus Mods \u{b7} Cyberpunk 2077",
                    0.41,
                    [
                        "41%",
                        "512 MB of 1.2 GB",
                        "8.4 MB/s",
                        "about 1 min left",
                        "8.4 MB/s \u{b7} about 1 min left",
                        "C",
                    ],
                    "",
                    "1",
                ),
                self.download_item(
                    "0918f6e5d4c3b2a1",
                    "paused",
                    "Cyber Engine Tweaks 1.35.0",
                    "Nexus Mods \u{b7} Cyberpunk 2077",
                    0.19,
                    [
                        "19%",
                        "19 MB of 48 MB",
                        "",
                        "",
                        "Paused \u{b7} 19 MB of 48 MB",
                        "C",
                    ],
                    "",
                    "2",
                ),
                head("WAITING", "1"),
                self.download_item(
                    "5566778899aabbcc",
                    "waiting",
                    "GE-Proton10-20",
                    "GitHub release",
                    -1.0,
                    ["", "", "", "", "Waiting", "G"],
                    "",
                    "3",
                ),
                head("DONE", "2"),
                self.download_item(
                    "ccbbaa9988776655",
                    "done",
                    "ReShade 6.5.1 setup",
                    "reshade.me",
                    1.0,
                    [
                        "100%",
                        "9.1 MB",
                        "",
                        "",
                        "Done \u{b7} 9.1 MB \u{b7} 20:11",
                        "R",
                    ],
                    "",
                    "",
                ),
                self.download_item(
                    "deadbeef00112233",
                    "failed",
                    "DLSS 310.3.0 (nvngx_dlss.dll)",
                    "TechPowerUp",
                    -1.0,
                    [
                        "",
                        "",
                        "",
                        "",
                        "Failed \u{b7} the server could not be reached",
                        "D",
                    ],
                    "the server could not be reached",
                    "",
                ),
            ]),
        );
        sg("cursor", n(1.0));
        sg("position-text", s("1 of 5"));
        sg("empty-text", s(""));
        sg(
            "summary-line",
            s("2 downloading \u{b7} 1 waiting \u{b7} 8.4 MB/s"),
        );
        sg("total-progress", n(0.38));
        sg("act-text", s(""));
        sg("pause-text", s("Pause"));
        sg("remove-text", s("Cancel"));
        sg("paused-all", b(false));
        sg("all-text", s("Pause all"));
        sg("simultaneous", n(3.0));
        sg("simultaneous-text", s("3 at once"));
        sg("speed-limit", n(5120.0));
        sg("speed-limit-text", s("5 MB/s"));
        sg("folder-text", s("~/Downloads/Foyer"));
    }
}
