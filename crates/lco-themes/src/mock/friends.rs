//! The mock data of the `Friends` global (theme API 1.60, 1.63): friends in every state, with and without a picture, one who writes, and an
//! open chat with a pause in it and a message on its way, so a theme author sees all of it in `lco-theme dev`. The people are made up.

use super::*;

impl MockApp {
    fn friend(&self, id: &str, name: &str, state: &str, line: &str, more: [&str; 3]) -> Value {
        let [detail, section, heading] = more;
        self.sc("Friend")
            .set("id", id)
            .set("name", name)
            .set("state", state)
            .set("line", line)
            .set("detail", detail)
            .set("picture", px(id.len() as u32 + name.len() as u32, 128, 128))
            .set("has-picture", id != "f3")
            .set("initial", &name[..1])
            .set("figure-id", format!("preset:r{}-1", name.len()).as_str())
            .set("unread", if id == "f2" { 2 } else { 0 })
            .set("typing", id == "f2")
            .set("joins", state == "playing")
            .set("invites", id == "f1")
            .set("favourite", id == "f1")
            .set("when-text", "")
            .set("section", section)
            .set("heading", heading)
            .set("asked", if id == "f2" { "Invited" } else { "" })
            .build()
    }

    fn chat_line(&self, id: &str, mine: bool, text: &str, clock: &str, more: [&str; 2]) -> Value {
        let [when, state] = more;
        self.sc("ChatLine")
            .set("id", id)
            .set("mine", mine)
            .set("text", text)
            .set("clock", clock)
            .set("when-text", when)
            .set("first", id != "l2")
            .set("state", state)
            .build()
    }

    /// Set every member of the `Friends` global (once per instance, called by `populate`).
    pub(super) fn populate_friends(&self, inst: &ComponentInstance) {
        let sg = |p: &str, v: Value| self.set(inst, "Friends", p, v);
        let lines = |l: &[&str]| ApiSchema::model(l.iter().map(|x| s(x)).collect::<Vec<_>>());
        sg("available", b(true));
        sg("place", s("page"));
        sg("state", s("ready"));
        sg("state-text", s(""));
        sg("state-action", s(""));
        sg(
            "me",
            self.friend("me", "Player One", "online", "Online", [""; 3]),
        );
        sg("online", n(3.0));
        sg("online-text", s("Online: 3"));
        sg("unread", n(2.0));
        sg("requests", n(1.0));
        sg("tabs", lines(&["Friends", "Messages", "Requests"]));
        sg("tab-notes", lines(&["3", "2", "1"]));
        sg("tab-kinds", lines(&["friends", "messages", "requests"]));
        sg("tab", n(0.0));
        let on = "online";
        let off = "offline";
        sg(
            "items",
            ApiSchema::model(vec![
                self.friend(
                    "f1",
                    "Amber Fox",
                    "playing",
                    "Mock Game",
                    ["Chapter 3", on, "Online: 3"],
                ),
                self.friend("f2", "Quiet River", "online", "Online", ["", on, ""]),
                self.friend("f3", "Moss", "away", "Away", ["", on, ""]),
                self.friend(
                    "f4",
                    "Tin Robot",
                    off,
                    "Last online 9 hours ago",
                    ["", off, "Offline: 2"],
                ),
                self.friend(
                    "f5",
                    "A Friend With A Rather Long Name",
                    off,
                    "Last online 3 weeks ago",
                    ["", off, ""],
                ),
            ]),
        );
        sg("cursor", n(0.0));
        sg("columns", n(1.0));
        sg("position-text", s("1 of 5"));
        sg("empty-text", s(""));
        sg("chat-open", b(false));
        sg(
            "chat",
            self.friend(
                "f1",
                "Amber Fox",
                "playing",
                "Mock Game",
                ["Chapter 3", "", ""],
            ),
        );
        sg(
            "lines",
            ApiSchema::model(vec![
                self.chat_line(
                    "l1",
                    false,
                    "Are you there?",
                    "20:58",
                    ["Today 20:58", "sent"],
                ),
                self.chat_line(
                    "l2",
                    false,
                    "We are at the bridge and could use one more, if you have an hour.",
                    "20:58",
                    ["", "sent"],
                ),
                self.chat_line(
                    "l3",
                    true,
                    "Give me five minutes",
                    "21:14",
                    ["Today 21:14", "sent"],
                ),
                self.chat_line("l4", true, "On my way", "21:19", ["", "sending"]),
            ]),
        );
        sg("chat-state", s("ready"));
        sg("chat-empty", s(""));
        sg("chat-more", b(true));
        sg("chat-note", s("Amber Fox invites you to Mock Game"));
        sg("chat-scroll", n(0.0));
        sg("draft", s(""));
        sg("write-text", s("Write a message"));
        sg("asking", b(false));
        sg("ask-title", s("Play with Quiet River"));
        sg("ask-text", s("Mock Game"));
        let way = |id: &str, icon: &str, label: &str, detail: &str| {
            self.sc("Choice")
                .set("id", id)
                .set("label", label)
                .set("detail", detail)
                .set("icon", icon)
                .set("enabled", true)
                .build()
        };
        sg(
            "ask-rows",
            ApiSchema::model(vec![
                way(
                    "invite",
                    "user-plus",
                    "Invite again",
                    "You invited them at 21:04.",
                ),
                way(
                    "stream",
                    "stream",
                    "Play together on your PC",
                    "Steam sends your game to them over the internet. They do not need it.",
                ),
            ]),
        );
        sg("ask-cursor", n(0.0));
        let hint = |g: &str, l: &str| {
            self.sc("Hint")
                .set("glyph", g)
                .set("label", l)
                .set("enabled", true)
                .set("face", g.to_uppercase())
                .build()
        };
        sg(
            "hints",
            ApiSchema::model(vec![
                hint("a", "Open the chat"),
                hint("x", "Invite"),
                hint("y", "Join"),
                hint("start", "Options"),
                hint("b", "Back"),
            ]),
        );
    }
}
