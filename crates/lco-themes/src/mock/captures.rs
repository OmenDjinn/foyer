//! The mock data of the `Captures` global (theme API 1.34): two captures (a clip
//! and a screenshot), the cursor on the clip, nothing grown, so a theme author sees the strip of the Share tab in `lco-theme dev`.
//! `Gallery` (1.42) gets the same two.

use super::*;

impl MockApp {
    fn capture_item(
        &self,
        id: &str,
        kind: &str,
        title: &str,
        when: &str,
        length: &str,
        seed: u32,
    ) -> Value {
        self.capture_of("", id, kind, title, when, length, seed)
    }

    /// One that knows its game (`Gallery.latest`, 1.49).
    #[allow(clippy::too_many_arguments)]
    fn capture_of(
        &self,
        key: &str,
        id: &str,
        kind: &str,
        title: &str,
        when: &str,
        length: &str,
        seed: u32,
    ) -> Value {
        let line = if length.is_empty() {
            when.to_string()
        } else {
            format!("{when} \u{b7} {length}")
        };
        self.sc("CaptureItem")
            .set("id", id)
            .set("kind", kind)
            .set("title", title)
            .set("line", line.as_str())
            .set("thumb", px(seed, 160, 90))
            .set("has-thumb", true)
            .set("length-text", length)
            .set("when-text", when)
            .set("key", key)
            .build()
    }

    /// Set every member of `Captures` (once per instance, called by `populate`).
    pub(super) fn populate_captures(&self, inst: &ComponentInstance) {
        let sg = |g: &str, p: &str, v: Value| self.set(inst, g, p, v);
        sg(
            "Captures",
            "items",
            ApiSchema::model(vec![
                self.capture_item("c1", "clip", "Mock Game", "Today 23:57", "0:30", 5),
                self.capture_item("c2", "shot", "Mock Game", "Today 23:41", "", 6),
            ]),
        );
        sg("Captures", "count", n(2.0));
        sg("Captures", "empty-text", s(""));
        sg("Captures", "cursor", n(0.0));
        sg("Captures", "preview-id", s(""));
        sg("Captures", "preview-state", s(""));
        sg("Captures", "preview-image", Value::Image(px(7, 320, 180)));
        sg("Captures", "preview-has-image", b(false));
        sg("Captures", "preview-progress", n(0.0));
        sg("Captures", "preview-time-text", s(""));
        sg("Captures", "preview-note", s(""));
        sg("Captures", "preview-at-start", b(false));
        sg("Captures", "preview-at-end", b(false));
        let hint = |g: &str, l: &str| {
            self.sc("Hint")
                .set("glyph", g)
                .set("label", l)
                .set("enabled", true)
                .set("face", g.to_uppercase())
                .build()
        };
        sg(
            "Captures",
            "preview-hints",
            ApiSchema::model(vec![
                hint("a", "Pause"),
                hint("dpad-h", "Skip 5 s"),
                hint("lb+rb", "Previous / next"),
                hint("start", "Options"),
                hint("b", "Back"),
            ]),
        );
        sg("Captures", "menu-open", b(false));
        sg("Captures", "menu-title", s("Mock Game"));
        sg(
            "Captures",
            "menu",
            ApiSchema::model(vec![
                self.action("trim", "Trim", "main"),
                self.action("folder", "Open folder", "main"),
                self.action("delete", "Delete", "main"),
            ]),
        );
        sg("Captures", "trim-state", s(""));
        sg("Captures", "trim-strip", Value::Image(px(8, 192, 9)));
        sg("Captures", "trim-has-strip", b(false));
        sg("Captures", "trim-from", n(0.0));
        sg("Captures", "trim-to", n(1.0));
        sg("Captures", "trim-start-text", s(""));
        sg("Captures", "trim-title", s(""));
        sg("Captures", "trim-end-text", s(""));

        // 1.42: the wall of the Captures page: the same two, on one page; 1.49: and as the newest ones, which know their game
        for (member, key) in [("items", ""), ("latest", "g1-0000000000000000")] {
            sg(
                "Gallery",
                member,
                ApiSchema::model(vec![
                    self.capture_of(key, "c1", "clip", "Mock Game", "Today 23:57", "0:30", 5),
                    self.capture_of(key, "c2", "shot", "Mock Game", "Today 23:41", "", 6),
                ]),
            );
        }
        sg("Gallery", "count", n(2.0));
        sg(
            "Gallery",
            "count-text",
            s("1 video, 1 screenshot \u{b7} 41 MB"),
        );
        sg("Gallery", "empty-text", s(""));
        sg("Gallery", "columns", n(4.0));
        sg("Gallery", "rows", n(2.0));
        sg("Gallery", "cursor", n(0.0));
        sg("Gallery", "page", n(0.0));
        sg("Gallery", "pages", n(1.0));
        sg("Gallery", "page-text", s(""));
        sg(
            "Gallery",
            "kinds",
            ApiSchema::model(vec![s("Videos"), s("Screenshots"), s("All")]),
        );
        sg("Gallery", "kind", n(2.0));
        sg("Gallery", "game-text", s("All games"));
        sg("Gallery", "preview-id", s(""));
        sg("Gallery", "preview-state", s(""));
        sg("Gallery", "preview-image", Value::Image(px(7, 320, 180)));
        sg("Gallery", "preview-has-image", b(false));
        sg("Gallery", "preview-progress", n(0.0));
        sg("Gallery", "preview-time-text", s(""));
        sg("Gallery", "preview-note", s(""));
        sg("Gallery", "preview-at-start", b(false));
        sg("Gallery", "preview-at-end", b(false));
        sg(
            "Gallery",
            "preview-hints",
            ApiSchema::model(vec![
                hint("a", "Pause"),
                hint("dpad-h", "Skip 5 s"),
                hint("lb+rb", "Previous / next"),
                hint("start", "Options"),
                hint("b", "Back"),
            ]),
        );
        sg("Gallery", "menu-open", b(false));
        sg("Gallery", "menu-title", s("Mock Game"));
        sg(
            "Gallery",
            "menu",
            ApiSchema::model(vec![
                self.action("trim", "Trim", "main"),
                self.action("folder", "Open folder", "main"),
                self.action("delete", "Delete", "main"),
            ]),
        );
        sg("Gallery", "trim-state", s(""));
        sg("Gallery", "trim-strip", Value::Image(px(8, 192, 9)));
        sg("Gallery", "trim-has-strip", b(false));
        sg("Gallery", "trim-from", n(0.0));
        sg("Gallery", "trim-to", n(1.0));
        sg("Gallery", "trim-start-text", s(""));
        sg("Gallery", "trim-title", s(""));
        sg("Gallery", "trim-end-text", s(""));
    }
}
