//! The mock data of the `Updates` global (theme API 1.64): a new Foyer is out, with news long enough to scroll, so a theme author sees all
//! of the page in `lco-theme dev`.

use super::*;

const NEWS: &[(&str, &str, &str)] = &[
    ("head", "", "New"),
    (
        "item",
        "One update for everything.",
        "Foyer and all its parts come together, and what is new stands beside the button.",
    ),
    (
        "item",
        "Lutris comes along.",
        "It keeps a library of its own, and it can hold the same games as the Lutris of your system.",
    ),
    (
        "item",
        "Steam games come in by themselves.",
        "What you install in Steam is in your library a few seconds later.",
    ),
    (
        "item",
        "A shorter start.",
        "Foyer Setup has three pages, and nothing has to be installed first.",
    ),
    (
        "item",
        "",
        "A thing that needs no name of its own is a plain line, which may be long enough to go on in a second one.",
    ),
    ("head", "", "Repaired"),
    (
        "item",
        "",
        "Every row of the settings can be reached with a controller.",
    ),
    (
        "item",
        "",
        "A list that is as long as its page no longer jumps at its end.",
    ),
    (
        "text",
        "",
        "Your games, saves and settings are never touched.",
    ),
];

impl MockApp {
    fn update_row(&self, id: &str, kind: &str, text: &str, help: &str) -> Value {
        self.sc("UpdateRow")
            .set("id", id)
            .set("kind", kind)
            .set("text", text)
            .set("help", help)
            .set("flag", false)
            .set("enabled", true)
            .build()
    }

    /// Set every member of the `Updates` global (once per instance, called by `populate`).
    pub(super) fn populate_updates(&self, inst: &ComponentInstance) {
        let sg = |p: &str, v: Value| self.set(inst, "Updates", p, v);
        sg("state", s("ready"));
        sg("title", s("Foyer 0.3.1 is ready"));
        sg(
            "lines",
            ApiSchema::model(vec![
                s("62 MB. Foyer restarts once at the end."),
                s("You have 0.3.0."),
            ]),
        );
        sg("tone", s(""));
        sg("progress", n(-1.0));
        sg(
            "rows",
            ApiSchema::model(vec![
                self.update_row("get", "button", "Update now", ""),
                self.update_row("later", "button", "Later", ""),
                self.update_row(
                    "auto",
                    "toggle",
                    "Update by itself",
                    "Once a day, never while you play.",
                ),
                self.update_row(
                    "versions",
                    "page",
                    "Versions and repair",
                    "Every part with its version.",
                ),
            ]),
        );
        sg("buttons", n(2.0));
        sg("cursor", n(0.0));
        sg("news-title", s("What is new"));
        sg("news-side", s("Foyer 0.3.1"));
        let news = NEWS.iter().map(|(kind, lead, text)| {
            (self.sc("UpdateNews").set("kind", *kind).set("lead", *lead))
                .set("text", *text)
                .build()
        });
        sg("news", ApiSchema::model(news.collect::<Vec<_>>()));
        sg("news-empty", s(""));
        sg("reading", b(false));
    }
}
