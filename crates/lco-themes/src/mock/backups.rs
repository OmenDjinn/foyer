//! The mock data of the `Backups` global (theme API 1.54): the overview of the page "saves" with a game that needs a backup, a month of
//! backups and what takes the space, a list with every kind of row and every state, and one game with a backup kept for good, one with a
//! note and a safety copy, so a theme author sees all of the page in `lco-theme dev`.

use super::*;

impl MockApp {
    fn backup_row(&self, kind: &str, id: &str, name: &str, side: &str, more: [&str; 3]) -> Value {
        let [note, state, sign] = more;
        let game = kind == "game";
        self.sc("BackupRow")
            .set("kind", kind)
            .set("id", id)
            .set("name", name)
            .set("side-text", side)
            .set("note", note)
            .set("state", state)
            .set("sign", sign)
            .set("art", px(4, 36, 36))
            .set("has-art", game && state != "never")
            .set("initial", if game { &name[..1] } else { "" })
            .set("tile-generated", game && state == "changed")
            .set("dim", state == "none" || state == "unknown")
            .build()
    }

    fn backup_fact(&self, label: &str, value: &str, note: &str, tone: &str) -> Value {
        self.sc("BackupFact")
            .set("label", label)
            .set("value", value)
            .set("note", note)
            .set("tone", tone)
            .build()
    }

    fn backup_copy(&self, kind: &str, id: &str, when: &str, size: &str, more: [&str; 2]) -> Value {
        let [change, comment] = more;
        self.sc("BackupCopy")
            .set("kind", kind)
            .set("id", id)
            .set("when-text", when)
            .set("size-text", size)
            .set("change-text", change)
            .set("comment", comment)
            .set("locked", comment == "Before the last boss")
            .set("newest", id == "b4")
            .build()
    }

    /// Set every member of the `Backups` global (once per instance, called by `populate`).
    pub(super) fn populate_backups(&self, inst: &ComponentInstance) {
        let sg = |p: &str, v: Value| self.set(inst, "Backups", p, v);
        let lines = |l: &[&str]| ApiSchema::model(l.iter().map(|x| s(x)).collect::<Vec<_>>());
        sg("available", b(true));
        sg("state", s("ok"));
        sg("line", s("4 games \u{b7} 1.3 GB"));
        sg("tab", n(0.0));
        sg("tabs", lines(&["Overview", "Games"]));
        sg("ring", n(0.75));
        sg("ring-text", s("3/4"));
        sg("ring-note", s("backed up"));
        sg("verdict", s("1 game needs a backup"));
        sg("verdict-tone", s("warn"));
        sg(
            "verdict-lines",
            lines(&["Blue Harbor was played after its last backup."]),
        );
        sg(
            "facts",
            ApiSchema::model(vec![
                self.backup_fact("Games", "4", "of 9", ""),
                self.backup_fact("Backups", "11", "", ""),
                self.backup_fact("Space", "1.3 GB", "212 GB free", ""),
                self.backup_fact("Last backup", "5 h ago", "Alpha Strike", "warn"),
            ]),
        );
        let day = |i: usize| {
            let count = [0, 0, 1, 0, 2, 0, 0, 3, 1, 0][i % 10];
            self.sc("BackupDay")
                .set("share", count as f32 / 3.0)
                .set("count", count)
                .set(
                    "label",
                    match i {
                        0 => "1 Dec",
                        15 => "16 Dec",
                        29 => "Today",
                        _ => "",
                    },
                )
                .set("top", if i == 7 { "3" } else { "" })
                .build()
        };
        sg(
            "days",
            ApiSchema::model((0..30).map(day).collect::<Vec<_>>()),
        );
        sg("days-head", s("Backups by day"));
        sg("days-side", s("21 in 30 days"));
        let part = |share: f32, label: &str, value: &str, rest: bool| {
            self.sc("BackupPart")
                .set("share", share)
                .set("label", label)
                .set("value", value)
                .set("rest", rest)
                .build()
        };
        sg(
            "parts",
            ApiSchema::model(vec![
                part(0.62, "Alpha Strike", "826 MB", false),
                part(0.27, "Blue Harbor", "359 MB", false),
                part(0.11, "2 others", "146 MB", true),
            ]),
        );
        sg("parts-head", s("What takes the space"));
        sg("parts-side", s("1.3 GB"));
        sg(
            "note",
            s("The backups lie on another drive than the games' saves."),
        );
        sg(
            "rows",
            ApiSchema::model(vec![
                self.backup_row("head", "", "NEEDS A BACKUP", "1 game", [""; 3]),
                self.backup_row(
                    "game",
                    "2",
                    "Blue Harbor",
                    "2 days ago",
                    ["3 backups \u{b7} 359 MB", "changed", ""],
                ),
                self.backup_row("game", "4", "Crimson Tides", "never", ["", "never", ""]),
                self.backup_row("head", "", "SAFE", "1 game", [""; 3]),
                self.backup_row(
                    "game",
                    "1",
                    "Alpha Strike",
                    "5 h ago",
                    ["4 backups \u{b7} 826 MB", "safe", ""],
                ),
                self.backup_row("head", "", "NOTHING TO BACK UP", "3 games", [""; 3]),
                self.backup_row("game", "5", "Delta Quarry", "no saves", ["", "none", ""]),
                self.backup_row("game", "6", "Echo Valley", "not known", ["", "unknown", ""]),
                self.backup_row("game", "7", "Gamma Rift", "left out", ["", "out", ""]),
                self.backup_row("action", "all", "Back up all games", "", ["", "", "save"]),
            ]),
        );
        sg("cursor", n(1.0));
        sg("position-text", s("1 of 7"));
        sg("empty-text", s(""));
        sg("progress", n(-1.0));
        sg("progress-text", s(""));
        sg("has-detail", b(true));
        sg("detail-name", s("Blue Harbor"));
        sg("detail-art", Value::Image(px(4, 36, 36)));
        sg("detail-has-art", b(true));
        sg("detail-initial", s("B"));
        sg("detail-tile-generated", b(true));
        sg("detail-lines", lines(&["Played yesterday"]));
        sg("detail-verdict", s("Saved after the last backup"));
        sg("detail-tone", s("warn"));
        sg(
            "detail-facts",
            ApiSchema::model(vec![
                self.backup_fact("Last backup", "2 days ago", "", "warn"),
                self.backup_fact("Backups", "3", "", ""),
                self.backup_fact("Space", "359 MB", "", ""),
            ]),
        );
        let newest = || {
            vec![
                self.backup_copy(
                    "backup",
                    "b4",
                    "28 Dec 21:04",
                    "121 MB",
                    ["3 new, 12 changed", ""],
                ),
                self.backup_copy(
                    "backup",
                    "b3",
                    "26 Dec 18:40",
                    "119 MB",
                    ["1 changed", "Before the last boss"],
                ),
                self.backup_copy(
                    "backup",
                    "b2",
                    "21 Dec 23:57",
                    "119 MB",
                    ["The first one", ""],
                ),
            ]
        };
        sg("detail-copies", ApiSchema::model(newest()));
        sg(
            "detail-text",
            s("~/Games/blue-harbor/drive_c/users/me/Saves"),
        );
        sg("game-open", b(false));
        let mut copies = newest();
        copies.push(self.backup_copy("head", "", "BEFORE A RESTORE", "1", ["", ""]));
        copies.push(self.backup_copy(
            "safety",
            "s1",
            "25 Dec 20:11",
            "118 MB",
            ["Your saves of before a backup was put back", ""],
        ));
        sg("copies", ApiSchema::model(copies));
        sg("copy-cursor", n(0.0));
        sg("copies-empty-text", s(""));
        sg(
            "copy-facts",
            ApiSchema::model(vec![
                self.backup_fact("Files", "214", "", ""),
                self.backup_fact("Size", "121 MB", "", ""),
            ]),
        );
        sg("shot", Value::Image(px(7, 320, 180)));
        sg("has-shot", b(true));
        sg("shot-text", s("The picture in this save"));
    }
}
