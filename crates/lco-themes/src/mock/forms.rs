//! The mock's dialog, forms and pickers: the confirmation question and the dialog, the Properties
//! form and the settings form, the text entry and on-screen keyboard rows, the pickers and the
//! restore list.

use super::*;

/// The question the app's confirmation window asks in a golden state (`lco-theme dev` opens the
/// real `ConfirmScreen` with it, built as the app builds it: the kind's labels and danger colour,
/// a change list drawn as rows). `cancel` is the kind's cancelling label ("Not now" for the
/// overwritten-change question, 6.2). M4 ui merge: the theme kit hand-off of ui-m1.md.
#[derive(Debug, Clone, PartialEq)]
pub struct ConfirmQuestion {
    pub kind: crate::confirm::ConfirmKind,
    pub title: String,
    pub body: String,
    /// the rows of a change list (key, old, new, tone), one line each in the window
    pub rows: Vec<crate::confirm::ConfirmRowView>,
    pub allow: String,
    pub cancel: String,
}

impl ConfirmQuestion {
    /// The window as the app draws it (`Hub::confirm_view` in lco-ui): the row cursor on
    /// `row_focus`, the list from `row_top`, the detail line with the focused row in full, the
    /// action enabled once the last row has been in view (`seen_last`, spec 4.4 r28-CA-6), Cancel
    /// focused, and the app's hint for that state.
    pub fn view(
        &self,
        row_top: usize,
        row_focus: usize,
        seen_last: bool,
    ) -> crate::confirm::ConfirmView {
        let enabled = self.rows.is_empty() || seen_last;
        let detail = self
            .rows
            .get(row_focus)
            .map(|r| {
                if r.old.is_empty() && r.new.is_empty() {
                    r.key.to_string()
                } else {
                    format!("{}: {} -> {}", r.key, r.old, r.new)
                }
            })
            .unwrap_or_default();
        crate::confirm::ConfirmView {
            title: self.title.clone(),
            body: self.body.clone(),
            rows: self.rows.clone(),
            row_top,
            row_focus,
            detail,
            action: self.allow.clone(),
            cancel: self.cancel.clone(),
            focus: 0,
            action_enabled: enabled,
            danger: self.kind.danger(),
            hint: if enabled {
                "Left or Right to pick, A to answer, B to cancel"
            } else {
                "Scroll to read all: Down, or click a row and use the wheel. B to cancel"
            }
            .into(),
            ..Default::default()
        }
    }

    /// The row cursor after one Down (`by` 1) or Up (-1) with `fit` rows on screen, as the app's
    /// `Confirm::move_rows` moves it: (row_top, row_focus).
    pub fn step(&self, row_top: usize, row_focus: usize, fit: usize, by: isize) -> (usize, usize) {
        let n = self.rows.len();
        if n == 0 || fit == 0 {
            return (row_top, row_focus);
        }
        let to = (row_focus as isize + by).clamp(0, n as isize - 1) as usize;
        let mut top = row_top;
        if to < top {
            top = to;
        } else if to >= top + fit {
            top = to + 1 - fit;
        }
        (top.min(n.saturating_sub(fit)), to)
    }
}

impl MockApp {
    /// Present the dialog with `default-index` `i` (the Stop/Cancel pair has two buttons).
    pub fn set_dialog_default(&self, i: i32) {
        self.state.borrow_mut().dialog_default = i;
        self.refresh();
    }

    /// Present the dialog's two buttons the way the NXE host orders them: the confirming (danger)
    /// button first, Cancel second, so `danger-index` is 0 and `cancel-index` 1.
    pub fn set_dialog_stop_first(&self, on: bool) {
        self.state.borrow_mut().dialog_stop_first = on;
        self.refresh();
    }

    pub(super) fn dialog_spec(&self, default_index: i32) -> Value {
        let stop = if self.flags.get().hint_label {
            "Stop now"
        } else {
            "Stop"
        };
        let first = self.state.borrow().dialog_stop_first;
        match self.case {
            MockCase::LongConfirm => {
                let para = "Everything the game wrote since your last save is lost when it stops, including the progress of the current level, the items you picked up and the settings you changed in this session. ";
                return self
                    .sc("DialogSpec")
                    .set("id", "mock")
                    .set("kind", "confirm")
                    .set("title", "Stop the game and lose unsaved progress?")
                    .set("body", para.repeat(4).trim_end())
                    .set("buttons", vec!["Cancel", stop])
                    .set("default-index", default_index)
                    .set("danger-index", 1)
                    .set("cancel-index", 0)
                    .set("progress", -1.0f32)
                    .set("progress-text", "")
                    .set("confirm", false)
                    .build();
            }
            MockCase::ProgressDialog => {
                return self
                    .sc("DialogSpec")
                    .set("id", "mock")
                    .set("kind", "progress")
                    .set("title", "Copying saves")
                    .set("body", "12 of 30 files")
                    .set("buttons", vec!["Hide", "Cancel"])
                    .set("default-index", 0)
                    .set("danger-index", -1)
                    .set("cancel-index", 1)
                    .set("progress", 0.4f32)
                    .set("progress-text", "40%")
                    .set("confirm", false)
                    .build();
            }
            MockCase::StartDialog | MockCase::StartDialogLong => {
                return self.start_dialog(default_index);
            }
            _ => {}
        }
        self.sc("DialogSpec")
            .set("id", "mock")
            .set("kind", "confirm")
            .set("title", "Stop the game?")
            .set("body", "Unsaved progress is lost.")
            .set(
                "buttons",
                if first {
                    vec![stop, "Cancel"]
                } else {
                    vec!["Cancel", stop]
                },
            )
            .set("default-index", default_index)
            .set("danger-index", if first { 0 } else { 1 })
            .set("cancel-index", if first { 1 } else { 0 })
            .set("progress", -1.0f32)
            .set("progress-text", "")
            .set("subject-name", "Game 00")
            .set("subject-initial", "G")
            .set("subject-has-picture", true)
            .set("subject-picture", px(7, 64, 64))
            .set("subject-kind", "game")
            .set("confirm", true)
            .build()
    }

    /// 1.59: Steam asks which way to start a game that has more than one.
    fn start_dialog(&self, default_index: i32) -> Value {
        let short = self.case == MockCase::StartDialog;
        let ways: &[(&str, &str, &str)] = if short {
            &[("Play", "", "gamepad"), ("Play in VR", "", "vr")]
        } else {
            &[
                ("Play", "", "gamepad"),
                ("Play in VR", "OpenXR", "vr"),
                ("Play in VR", "Oculus", "vr"),
                ("Safe mode", "", "shield"),
                (
                    "Restore the settings (this can fix problems)",
                    "Settings",
                    "sliders",
                ),
                ("Level editor", "", "edit"),
                ("Dedicated server", "Runs without a picture", "globe"),
                ("Benchmark", "", "speed"),
            ]
        };
        let choice = |(i, (label, note, icon)): (usize, &(&str, &str, &str))| {
            self.sc("Choice")
                .set("id", i.to_string())
                .set("label", *label)
                .set("detail", *note)
                .set("icon", *icon)
                .set("enabled", true)
                .build()
        };
        let choices = ways.iter().enumerate().map(choice).collect();
        let words = ways.iter().map(|w| match w.1 {
            "" => w.0.to_string(),
            note => format!("{} ({note})", w.0),
        });
        let buttons: Vec<String> = words.chain(["Cancel launch".to_string()]).collect();
        let ticked = self.state.borrow().dialog_ticked;
        self.sc("DialogSpec")
            .set("id", "steam-start")
            .set("kind", "confirm")
            .set("title", "How do you want to start it?")
            .set("body", "Game 00 can be started in more than one way.")
            .set("buttons", buttons)
            .set("default-index", default_index)
            .set("danger-index", -1)
            .set("cancel-index", ways.len() as i32)
            .set("progress", -1.0f32)
            .set("progress-text", "")
            .set("subject-name", "Game 00")
            .set("subject-initial", "")
            .set("subject-has-picture", true)
            .set("subject-picture", px(7, 64, 64))
            .set("subject-kind", "game")
            .set("confirm", false)
            .set("choices", ApiSchema::model(choices))
            .set("choices-short", short)
            .set("tick-text", "Always use this option")
            .set("tick-note", "You can change it later in the game's options")
            .set("ticked", ticked.unwrap_or(!short))
            .build()
    }

    /// The question the app's confirmation window shows: in the `ConfirmOpen` case, by route,
    /// the command-like change on `properties` (30 old and new rows, a secret masked, spec 10.3
    /// `confirm-command`), else the category delete; in the `OverwrittenPrompt` case the
    /// overwritten-change question of 6.2 for the form's game (a plain row to save again and a
    /// secret row to enter again). `None` in every other case. The texts are the app's
    /// (`hub_confirm.rs`, `hub_properties.rs` in lco-ui).
    pub fn confirm_question(&self) -> Option<ConfirmQuestion> {
        use crate::confirm::{ConfirmKind, ConfirmRowView};
        // the hint-label flag changes the confirming button's label, the control of the golden
        // region `confirm-buttons` (tests/golden/states.toml)
        let label = |l: &str| {
            if self.flags.get().hint_label {
                format!("{l} now")
            } else {
                l.to_string()
            }
        };
        let row = |key: &str, old: &str, new: &str, tone: &str| ConfirmRowView {
            key: key.into(),
            old: old.into(),
            new: new.into(),
            tone: tone.into(),
        };
        let ask = |kind: ConfirmKind, title: &str, body: String, rows: Vec<ConfirmRowView>| {
            ConfirmQuestion {
                kind,
                title: title.into(),
                body,
                rows,
                allow: label(kind.action_label()),
                cancel: kind.cancel_label().into(),
            }
        };
        match self.case {
            MockCase::OverwrittenPrompt => {
                let name = self
                    .names
                    .get(self.form_game())
                    .cloned()
                    .unwrap_or_default();
                return Some(ask(
                    ConfirmKind::OverwrittenResave,
                    "Your change was overwritten, saved again?",
                    format!("Lutris rewrote the settings file of {name}."),
                    vec![
                        row("game.args", "-skipintro", "-skipintro --fast", ""),
                        row(
                            "system.env.STEAM_API_KEY",
                            "not set",
                            "set, enter it again",
                            "",
                        ),
                    ],
                ));
            }
            MockCase::ConfirmOpen => {}
            _ => return None,
        }
        if self.state.borrow().route == "properties" {
            let rows = (0..30)
                .map(|i| {
                    if i == 7 {
                        row(
                            "env STEAM_API_KEY",
                            "(hidden)",
                            "(hidden, changed)",
                            "danger",
                        )
                    } else {
                        row(
                            &format!("prelaunch_command {i:02}"),
                            &format!("/usr/bin/old-tool --run {i}"),
                            &format!("/usr/bin/new-tool --run {i}"),
                            "danger",
                        )
                    }
                })
                .collect();
            return Some(ask(
                ConfirmKind::CommandSetting,
                "Run these commands?",
                "These settings run commands when the game starts:".into(),
                rows,
            ));
        }
        Some(ask(
            ConfirmKind::CollectionDelete,
            "Delete category Shooters?",
            "Its 4 games stay in your library.".into(),
            vec![],
        ))
    }

    pub(super) fn action(&self, id: &str, label: &str, group: &str) -> Value {
        self.action_row(id, label, group).build()
    }

    pub(super) fn action_row(&self, id: &str, label: &str, group: &str) -> crate::schema::Row<'_> {
        self.sc("ActionItem")
            .set("id", id)
            .set("label", label)
            .set("group", group)
            .set("enabled", true)
            // 1.9: the row that ends the console (the app's `app.exit`), as the app flags it
            .set("quit", id == "app.exit")
    }

    pub(super) fn choice(&self, id: &str, label: &str, checked: bool) -> Value {
        self.sc("Choice")
            .set("id", id)
            .set("label", label)
            .set("shown", label)
            // 1.21: the kind of target (the controller layout picker) and its place
            .set("group", "plain")
            .set("slot", 1)
            .set("figure", "try:hair=crop")
            .set("checked", checked)
            .set("enabled", true)
            .build()
    }

    /// Counts are "not computed yet" while the library loads or an operation runs: an em dash.
    pub(super) fn counted(&self) -> bool {
        !matches!(self.case, MockCase::Loading | MockCase::Busy)
    }

    fn form_rows(&self) -> Vec<Value> {
        let row = |id: &str, kind: &str, label: &str| {
            self.sc("FormRow")
                .set("id", id)
                .set("kind", kind)
                .set("label", label)
                .set("enabled", true)
                .set("visible", true)
                .set("selected", -1)
                // 1.22: the label, and what the row shows after a colon
                .set("head-text", format!("{label}: Mock value"))
                // 1.21: the words of a row, as the host makes them
                .set("shown", if kind == "toggle" { "On" } else { "" })
                .set("note", "")
                .set(
                    "has-value",
                    !matches!(kind, "section" | "button" | "link" | "info"),
                )
                .set("side-text", "")
                .set("can-reset", false)
                .set("opens", if kind == "choice" { "choices" } else { "" })
                // 1.21: the gear menu and the picker of a controller layout row
                .set("gear", kind == "choice")
                .set(
                    "actions",
                    vec![self.choice("fullscreen:reset", "Reset to default", false)],
                )
                .set("picker", kind == "choice")
                .set("together", kind == "choice")
                .set("own", "pad:a")
                .set("plain-count", 2)
                .set("pad-mask", 5)
                .set("plain-at", 1)
                // 1.21: the avatar form: a brush on a colour row, the camera close on a part of the face
                .set("swatch", kind == "choice")
                .set("camera", if kind == "choice" { "near" } else { "" })
        };
        vec![
            row("s1", "section", "Display").build(),
            row("fullscreen", "toggle", "Fullscreen")
                .set("flag", true)
                // 1.14: the control a row is about, as a layout page names it
                .set("glyph", "a")
                // 1.44: its part of the controller, and the controller the row is about
                .set("pad-lit", 1)
                .set("pad-model", "xbox")
                .build(),
            row("monitor", "choice", "Monitor")
                .set(
                    "choices",
                    vec![
                        self.choice("dp1", "DP-1", true),
                        self.choice("dp2", "DP-2", false),
                    ],
                )
                .set("selected", 0)
                .set("text", "DP-1")
                .build(),
            row("scale", "slider", "Scale")
                .set("num", 1.0f32)
                .set("min", 0.5f32)
                .set("max", 2.0f32)
                .set("step", 0.1f32)
                .build(),
            row("name", "text", "Name").set("text", "Player").build(),
            row("key", "secret", "API key")
                .set("secret-set", true)
                .build(),
            row("path", "path", "Games folder")
                .set("text", "/games")
                .build(),
            row("reset", "button", "Reset").build(),
            row("note", "info", "Mock form: every kind of row.").build(),
        ]
    }

    pub(super) fn osk(&self) -> Vec<Value> {
        let key = |l: &str, a: &str, w: i32| {
            self.sc("OskKey")
                .set("label", l)
                .set("action", a)
                .set("wide", w)
                .set("kind", "key")
                .set("enabled", true)
                .build()
        };
        ["qwertyuiop", "asdfghjkl", "zxcvbnm"]
            .iter()
            .map(|r| {
                self.sc("OskRow")
                    .set(
                        "keys",
                        r.chars()
                            .map(|ch| key(&ch.to_string(), &ch.to_string(), 1))
                            .collect::<Vec<_>>(),
                    )
                    .build()
            })
            .collect()
    }

    /// 1.21 `TextEntry.pad-grid`: the console's letters, fixed, lower case (lco-themes does not depend on lco-core).
    pub(super) fn pad_grid(&self) -> Vec<Value> {
        self.key_rows(&["abcdefg123", "hijklmn456", "opqrstu789", "vwxyz-@_0."])
    }

    /// 1.49 `TextEntry.type-grid`: the same in the order of a typewriter.
    pub(super) fn type_grid(&self) -> Vec<Value> {
        self.key_rows(&["1234567890", "qwertyuiop", "asdfghjkl'", "zxcvbnm,.-"])
    }

    fn key_rows(&self, lines: &[&str]) -> Vec<Value> {
        lines
            .iter()
            .map(|r| {
                let keys: Vec<Value> = r
                    .chars()
                    .map(|ch| {
                        self.sc("OskKey")
                            .set("label", ch.to_string())
                            .set("action", format!("char:{ch}"))
                            .set("wide", 1)
                            .set("kind", "char")
                            .set("enabled", true)
                            .build()
                    })
                    .collect();
                self.sc("OskRow").set("keys", keys).build()
            })
            .collect()
    }

    /// 1.21 `TextEntry.side-keys`: the six keys at the sides; the mock's done label is "Enter", and capitals are on
    /// so that key 2 shows its lit state.
    pub(super) fn side_keys(&self) -> Vec<Value> {
        [
            ("Cursor", "left", "move", true, false),
            ("Symbols", "symbols", "symbols", true, false),
            ("Caps", "shift", "shift", true, true),
            ("Cursor", "right", "move", true, false),
            ("Clear", "clear", "clear", true, false),
            ("Enter", "done", "done", true, false),
        ]
        .iter()
        .map(|&(label, action, kind, enabled, active)| {
            self.sc("OskKey")
                .set("label", label)
                .set("action", action)
                .set("wide", 1)
                .set("kind", kind)
                .set("enabled", enabled)
                .set("active", active)
                .build()
        })
        .collect()
    }

    /// The rows of the picker on `layer` for `owner` (`Nav.layer-params`): the categories of
    /// add-to-category (6.4), the backups of Restore previous (owner `props-restore`, 6.2), else
    /// two plain choices.
    pub(super) fn picker_rows(&self, layer: &str, owner: &str) -> Vec<Value> {
        if layer == "picker" && owner == "props-restore" {
            return self.restore_rows();
        }
        if layer != "add-to-category" {
            return vec![
                self.choice("a", "Option A", false),
                self.choice("b", "Option B", true),
            ];
        }
        // "New category..." first (Choice.id "new"), then every category with its check and count
        let mut v = vec![
            self.sc("Choice")
                .set("id", "new")
                .set("label", "New category...")
                .set("checked", false)
                .set("enabled", true)
                .build(),
        ];
        for (i, c) in self.category_rows().iter().enumerate() {
            v.push(
                self.sc("Choice")
                    .set("id", c.id.clone())
                    .set("label", c.name.clone())
                    .set("checked", i % 4 == 0)
                    .set("enabled", true)
                    .set("count", c.count)
                    .set("has-count", self.counted())
                    // a category that holds some of the games a choice is about
                    .set("mixed", i == 2)
                    .set("color", Color::from_rgb_u8(80, 160, 200))
                    .set("has-color", i == 1)
                    .build(),
            );
        }
        v
    }

    /// Restore previous (6.2, 4.4 `list-backups`): the backups of the form's game, newest first.
    /// The game was installed again on 2026-11-21, so the two oldest are from the earlier install:
    /// greyed "From an earlier install" (not restorable, D73); the oldest of all is "Original".
    pub(super) fn restore_rows(&self) -> Vec<Value> {
        let row = |id: &str, label: &str, detail: &str, enabled: bool| {
            self.sc("Choice")
                .set("id", id)
                .set("label", label)
                .set("detail", detail)
                .set("checked", false)
                .set("enabled", enabled)
                .build()
        };
        vec![
            row("b4", "2026-11-24 21:40", "", true),
            row("b3", "2026-11-23 18:02", "", true),
            row("b2", "2026-11-20 09:15", "From an earlier install", false),
            row(
                "b1",
                "Original",
                "2026-11-02 14:30, from an earlier install",
                false,
            ),
        ]
    }

    fn pair(
        &self,
        id: &str,
        key: &str,
        value: &str,
        inherited: Option<&str>,
        secret: bool,
        error: &str,
    ) -> Value {
        self.sc("Pair")
            .set("id", id)
            .set("key", key)
            .set("value", if secret { "" } else { value })
            .set("secret", secret)
            .set("secret-set", secret)
            .set("error", error)
            .set("inherited", inherited.is_some())
            .set("source", inherited.unwrap_or(""))
            // 1.21: the value as shown (a secret hidden) and where an inherited one comes from
            .set(
                "shown",
                if secret {
                    "\u{2022}\u{2022}\u{2022}\u{2022}"
                } else {
                    value
                },
            )
            .set("note", if inherited.is_some() { "Default" } else { "" })
            // 1.22: the key, the value shown and for an inherited pair its note
            .set("line", format!("{key}\n{value}"))
            .build()
    }

    /// The game the Properties form is about: the game key of the route's params (the app's
    /// `game.properties` opens `properties` with the key), else the first game.
    pub(super) fn form_game(&self) -> usize {
        let st = self.state.borrow();
        let key = if st.route == "properties" {
            st.route_params.clone()
        } else {
            String::new()
        };
        drop(st);
        self.index_of_key(&key).unwrap_or(0)
    }

    /// The Properties pages of game `g` (6.2: a page with no rows is not shown): all five for a
    /// Wine or Steam game, no Runner page for a runner without options (Linux, an unknown one),
    /// Launch and Organize only while the helper is missing.
    pub(super) fn form_page_ids(&self, g: usize) -> Vec<&'static str> {
        if self.case == MockCase::NoHelper {
            return vec!["launch", "organize"];
        }
        let pages = self.case == MockCase::LaunchPages;
        match self.runner_of(g).0 {
            "wine" if pages => vec![
                "launch", "runner", "dlss", "system", "env", "advanced", "organize",
            ],
            "wine" | "steam" if pages => {
                vec!["launch", "runner", "system", "env", "advanced", "organize"]
            }
            "wine" | "steam" => vec!["launch", "runner", "system", "advanced", "organize"],
            _ if pages => vec!["launch", "system", "env", "advanced", "organize"],
            _ => vec!["launch", "system", "advanced", "organize"],
        }
    }

    /// Show page `id` of the Properties form (a golden state's `page`; Rust owns the page, 6.2).
    /// An error when the route is not `properties` or the form has no such page.
    pub fn set_form_page(&self, id: &str) -> Result<(), String> {
        if self.state.borrow().route != "properties" {
            return Err(format!(
                "page '{id}': the page is the Properties form's (route properties)"
            ));
        }
        let ids = self.form_page_ids(self.form_game());
        let i = ids.iter().position(|p| *p == id).ok_or(format!(
            "page '{id}': this form's pages are {}",
            ids.join(", ")
        ))?;
        self.state.borrow_mut().form_page = i;
        self.refresh();
        Ok(())
    }

    /// The Properties form (route `properties`, spec 6.2) of game `g` on page `page` of its
    /// pages ([`Self::form_page_ids`]): the rows follow the game's runner (Wine, Steam with its
    /// client arguments and the note about Steam's own launch options, Linux), the helper-missing
    /// row in the `NoHelper` case.
    pub(super) fn properties_form(&self, g: usize, page: usize) -> Value {
        let dirty = self.case == MockCase::FormDirty;
        let errors = dirty || self.case == MockCase::ErrorText;
        let no_helper = self.case == MockCase::NoHelper;
        let (runner, runner_label) = self.runner_of(g);
        let name = self.names.get(g).cloned().unwrap_or_default();
        let key = format!("g1-{g:016x}");
        let row = |id: &str, kind: &str, label: &str| {
            self.sc("FormRow")
                .set("id", id)
                .set("kind", kind)
                .set("label", label)
                .set("enabled", true)
                .set("visible", true)
                .set("selected", -1)
                // 1.22: the label, and what the row shows after a colon
                .set("head-text", format!("{label}: Mock value"))
                .set("inherited", false)
                .set("inherited-from", "")
                .set("default-text", "")
                .set("unset", false)
                .set("dirty", false)
        };
        let inherited = |id: &str, kind: &str, label: &str, from: &str, text: &str| {
            row(id, kind, label)
                .set("inherited", true)
                .set("inherited-from", from)
                .set("default-text", text)
        };
        let ids = self.form_page_ids(g);
        let page = page.min(ids.len() - 1);
        let helper = "/home/mock/.local/share/lutris-console/helper/lco_lutris_helper.py";
        let args = || {
            row("args", "text", "Arguments")
                .set("text", if dirty { LONG_ARGS } else { "-skipintro" })
                .set("dirty", dirty)
                .set("placeholder", "Arguments passed to the game")
                .build()
        };
        // the app sends no Save row and no "Add variable" row: a theme draws Save from
        // `Form.save-label` and the add line from the pairs row (6.2; M4 theme-base merge,
        // theme-base.md step 2 note to themekit)
        let rows: Vec<Value> = match ids[page] {
            "launch" => {
                let mut v = vec![
                    row("info-name", "info", &format!("Name: {name}")).build(),
                    row("info-runner", "info", &format!("Runner: {runner_label}")).build(),
                    row(
                        "info-config",
                        "info",
                        &format!("Lutris config file: mock-game-{g}-1700000000.yml"),
                    )
                    .build(),
                ];
                if no_helper {
                    // 6.2 "Empty and error states": why, with the cause line of --check-helper
                    v.push(
                        row(
                            "helper-missing",
                            "info",
                            &format!(
                                "Lutris options are not available. Cause: helper file missing at {helper}"
                            ),
                        )
                        .build(),
                    );
                } else {
                    match runner {
                        "steam" => {
                            v.push(args());
                            // the runner's own arguments, a separate row with another label (6.2)
                            v.push(
                                row("steam.args", "text", "Steam client arguments")
                                    .set("text", "-silent")
                                    .set("placeholder", "Arguments passed to Steam")
                                    .build(),
                            );
                            v.push(
                                row(
                                    "steam-own-options",
                                    "info",
                                    "Steam keeps its own per-game launch options; this app does not read them",
                                )
                                .build(),
                            );
                        }
                        _ => {
                            v.push(
                                row("exe", "path", "Executable")
                                    .set(
                                        "text",
                                        if runner == "wine" {
                                            "/games/mock/MockGame.exe"
                                        } else {
                                            "/games/mock/mock-game"
                                        },
                                    )
                                    .build(),
                            );
                            v.push(args());
                            v.push(
                                inherited(
                                    "working_dir",
                                    "path",
                                    "Working directory",
                                    "default",
                                    "/games/mock",
                                )
                                .build(),
                            );
                        }
                    }
                    v.push(
                        row("prelaunch_command", "text", "Pre-launch command")
                            .set("text", if errors { "sh -c \"echo" } else { "" })
                            .set(
                                "error",
                                if errors {
                                    "This value is not valid for Pre-launch command."
                                } else {
                                    ""
                                },
                            )
                            .set("help", "Runs before the game starts")
                            .build(),
                    );
                    v.push(row("restore", "button", "Restore previous").build());
                }
                v
            }
            "runner" if runner == "steam" => vec![
                row(
                    "steam.start_in_big_picture",
                    "toggle",
                    "Start Steam in Big Picture mode",
                )
                .build(),
            ],
            "runner" => vec![
                row("wine.version", "choice", "Wine version")
                    .set(
                        "choices",
                        vec![
                            self.choice("ge-9", "wine-ge-9", true),
                            self.choice("system", "System Wine", false),
                        ],
                    )
                    .set("selected", 0)
                    .set("text", "wine-ge-9")
                    .build(),
                inherited("wine.dxvk", "toggle", "DXVK", "runner", "On")
                    .set("flag", true)
                    .build(),
                row("wine.esync", "toggle", "Esync")
                    .set("flag", dirty)
                    .set("dirty", dirty)
                    .build(),
                row("wine.fsr", "toggle", "FSR").set("unset", true).build(),
            ],
            "system" => vec![
                inherited("system.gamemode", "toggle", "GameMode", "system", "On")
                    .set("flag", true)
                    .build(),
                row("system.mangohud", "toggle", "MangoHud").build(),
                row("env-section", "section", "Environment").build(),
                row("system.env", "pairs", "Environment variables")
                    .set("dirty", dirty)
                    .set(
                        "pairs",
                        vec![
                            self.pair(
                                "env/DXVK_HUD",
                                "DXVK_HUD",
                                if dirty { "fps,frametimes" } else { "fps" },
                                None,
                                false,
                                "",
                            ),
                            self.pair("env/STEAM_API_KEY", "STEAM_API_KEY", "", None, true, ""),
                            self.pair("env/LANG", "LANG", "en_US.UTF-8", Some("system"), false, ""),
                            self.pair(
                                "env/WINEDEBUG",
                                "WINEDEBUG",
                                "-all",
                                Some("runner"),
                                false,
                                "",
                            ),
                            self.pair(
                                "env/1BAD",
                                "1BAD",
                                "x",
                                None,
                                false,
                                if errors {
                                    "A name starts with a letter"
                                } else {
                                    ""
                                },
                            ),
                        ],
                    )
                    .build(),
            ],
            "dlss" => vec![
                row("dlss.enable", "toggle", "DLSS upscaler")
                    .set("flag", true)
                    .build(),
                row("dlss.preset", "choice", "Quality")
                    .set(
                        "choices",
                        vec![
                            self.choice("quality", "Quality", true),
                            self.choice("balanced", "Balanced", false),
                        ],
                    )
                    .set("selected", 0)
                    .set("text", "Quality")
                    .build(),
                row(
                    "dlss.note",
                    "info",
                    "The game's own DLSS library is used when it ships one",
                )
                .build(),
            ],
            "env" => vec![
                row("env.vars", "pairs", "Environment variables")
                    .set(
                        "pairs",
                        vec![self.pair("env/DXVK_HUD", "DXVK_HUD", "fps", None, false, "")],
                    )
                    .build(),
            ],
            "advanced" => match runner {
                "wine" => vec![
                    row("system.prefix_command", "text", "Command prefix").build(),
                    inherited("runner.overrides", "pairs", "DLL overrides", "runner", "")
                        .set(
                            "pairs",
                            vec![self.pair(
                                "runner.overrides/d3d11",
                                "d3d11",
                                "n,b",
                                Some("runner"),
                                false,
                                "",
                            )],
                        )
                        .build(),
                ],
                "steam" => vec![
                    row("system.prefix_command", "text", "Command prefix").build(),
                    row("appid", "text", "Application ID")
                        .set("text", format!("{}", 620 + g))
                        .build(),
                    row(
                        "run_without_steam",
                        "toggle",
                        "DRM free mode (Do not launch Steam)",
                    )
                    .build(),
                    row("steamless_binary", "path", "Game binary path").build(),
                ],
                _ => vec![
                    row("system.prefix_command", "text", "Command prefix").build(),
                    row("ld_preload", "path", "Preload library").build(),
                ],
            },
            _ => {
                let status = Self::status_of(g)
                    .and_then(|s| STATUSES.iter().find(|x| x.0 == s))
                    .map(|x| x.1);
                vec![
                    row("org.status", "status", "Status")
                        .set("text", status.unwrap_or(""))
                        .set("unset", status.is_none())
                        .build(),
                    row("org.rating", "rating", "Rating")
                        .set("min", 0.0f32)
                        .set("max", 10.0f32)
                        .set("step", 1.0f32)
                        .set("unset", true)
                        .build(),
                    row("org.tags", "tags", "Tags")
                        .set("text", "Co-op, Couch")
                        .build(),
                    row("org.notes", "longtext", "Notes")
                        .set("text", "Use the fan patch.")
                        .build(),
                    row("org.f2", "choice", "Difficulty")
                        .set("unset", true)
                        .build(),
                ]
            }
        };
        let changes = if dirty { 3 } else { 0 };
        let save_label = if changes > 0 {
            format!("Save ({changes} changes)")
        } else {
            "Save".into()
        };
        let lutris_page = ids[page] != "organize";
        let mut footer = vec![];
        if errors {
            footer.push("Not saved: This value is not valid for Pre-launch command.".to_string());
        }
        if self.case == MockCase::LutrisOpen && lutris_page {
            footer.push("Lutris is open. Pressing Save in a Lutris Configure window can overwrite this change.".into());
        }
        if no_helper && lutris_page {
            // 6.2: how to fix it, the install path in the footer
            footer.push(format!(
                "Run scripts/install.sh to put the helper at {helper}"
            ));
        }
        let title = |id: &str| match id {
            "launch" => "Launch",
            "runner" => "Runner",
            "system" => "System",
            "advanced" => "Advanced",
            "dlss" => "DLSS",
            "env" => "Environment",
            _ => "Organize",
        };
        let icon = |id: &str| match id {
            "launch" => "play",
            "runner" => "cpu",
            "system" => "monitor",
            "advanced" => "sliders",
            "dlss" => "cpu",
            "env" => "sliders",
            _ => "tag",
        };
        self.sc("Form")
            .set("id", format!("properties:{key}"))
            .set("title", "Properties")
            .set("subtitle", name.clone())
            .set("pages", ids.iter().map(|i| title(i)).collect::<Vec<_>>())
            .set("page-ids", ids.to_vec())
            .set("brief", "")
            // 1.21: how it is drawn, the counts of the page's rows, and the row B goes up with
            .set(
                "style",
                if key == "global" {
                    "properties"
                } else {
                    "layout"
                },
            )
            .set("direct", true)
            .set("nested", false)
            .set("setting-count", 3)
            .set("button-count", 1)
            .set("up", "vm:back")
            // 1.21: a layout form says no level
            .set("level", "")
            .set("sub-row", -1)
            .set("own-back", false)
            .set("pad-model", "")
            .set(
                "page-icons",
                ids.iter().map(|i| icon(i)).collect::<Vec<_>>(),
            )
            .set("page", page as i32)
            .set("rows", rows)
            .set("can-save", changes > 0)
            .set("save-label", save_label)
            .set("dirty", dirty)
            .set("can-revert", dirty)
            .set("footer", footer.join("\n"))
            .build()
    }

    pub(super) fn settings_form(&self) -> Value {
        self.sc("Form")
            .set("id", "settings")
            .set("brief", "")
            .set("page-ids", vec!["profile", "sound"])
            .set("page-glyphs", vec!["profile", "sound"])
            .set("note", "From the shared layout")
            .set("ring", vec!["One", "Two"])
            .set("style", "")
            .set("direct", false)
            .set("nested", true)
            .set("setting-count", 2)
            .set("button-count", 0)
            .set("up", "")
            // 1.21: the drill-down, with values that are not the defaults: one row's choices are shown
            .set("level", "choices")
            .set("sub-row", 0)
            .set("own-back", true)
            // 1.44: the controller drawn beside a layout
            .set("pad-model", "xbox")
            .set("title", "Settings")
            .set("pages", vec!["General", "Display"])
            .set("page", 0)
            .set("rows", self.form_rows())
            .set("can-save", true)
            .set("footer", "/home/mock/.config/lutris-console/config.toml")
            .build()
    }

    /// The text entry by its owner (`Nav.layer-params` of a `text-entry` or `osk` layer).
    pub(super) fn text_entry(&self, inst: &ComponentInstance, owner: &str) {
        let sg = |p: &str, v: Value| self.set(inst, "TextEntry", p, v);
        let error_case = self.case == MockCase::ErrorText;
        let (title, value, placeholder, error, hint, multiline, layout) =
            match owner.split(':').next().unwrap_or("") {
                "create" if owner == "create:category" => (
                    "New category",
                    if error_case { "Shooters" } else { "" },
                    "Category name",
                    if error_case {
                        "A category with that name exists"
                    } else {
                        ""
                    },
                    "",
                    false,
                    "text",
                ),
                "create" if owner.starts_with("create:tag") => (
                    "New tag",
                    "Co",
                    "Tag name",
                    "",
                    "Tags are only in this app",
                    false,
                    "text",
                ),
                "create" => ("New", "", "Name", "", "", false, "text"),
                "rename" => (
                    "Rename category",
                    "Shooters",
                    "Category name",
                    "",
                    "",
                    false,
                    "text",
                ),
                "field-options" => (
                    "Options",
                    "Easy\nNormal\nHard",
                    "One option per line",
                    "",
                    "One option per line",
                    true,
                    "text",
                ),
                "rules-limit" => ("Limit", "25", "0", "", "0 means no limit", false, "number"),
                "form" if owner == "form:args" => {
                    ("Arguments", LONG_ARGS, "Arguments", "", "", false, "text")
                }
                _ => ("Search", "", "Search games", "", "", false, "text"),
            };
        let len = value.chars().count();
        // a long value keeps the caret three characters from the end (spec 10.3 text-entry-long)
        let cursor = if len > 100 { len - 3 } else { len };
        let before: String = value.chars().take(cursor).collect();
        sg("owner", s(if owner.is_empty() { "search" } else { owner }));
        sg("title", s(title));
        sg("value", s(value));
        sg("placeholder", s(placeholder));
        sg("cursor", n(cursor as f64));
        sg(
            "before-cursor",
            s(if self.flags.get().no_before_cursor {
                ""
            } else {
                &before
            }),
        );
        sg("error", s(error));
        sg("hint", s(hint));
        sg("multiline", b(multiline));
        sg("layout", s(layout));
        let sugg: Vec<Value> = if owner.starts_with("create:tag") {
            vec![
                self.choice("t1", "Co-op", false),
                self.choice("t2", "Couch", false),
            ]
        } else {
            vec![]
        };
        sg("suggestions", sugg.into_value());
    }
}
