// SPDX-License-Identifier: GPL-3.0-only
//! The settings page of an extension (E3-5f.6): the rows come from `lco_ext::page::settings_view` (the same description the
//! Hub builds its form from), and the page is one of the console's forms (`Forms.current`) on the route "properties" with the
//! params `ext:<id>`, like the launch options. Every change is a job on the extension worker (`ext.rs`); the page is made
//! again from what the host stores when it is done, so what is shown is what was kept.
//!
//! Row ids are `x:<key>`; a multiselect shows one toggle row per option, `x:<key>#<n>`. A secret is never shown: its row says
//! only whether one is set, and typing one starts empty and is masked. Nothing here logs a value.

use super::ext::Job;
use super::*;
use lco_ext::page::{self, SettingsView};
use lco_ext::settings::FormRow;

/// The app's own switch, which is not a setting of the extension.
const KEYS_ROW: &str = "x:__keys_in_file";
/// What stands for a key that is set.
const DOTS: &str = "\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}";

/// A number as a short line.
fn num_text(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

/// The row of `form` that an id names, and the option number of a multiselect's toggle.
fn row_of<'a>(v: &'a SettingsView, id: &str) -> Option<(&'a FormRow, Option<usize>)> {
    let key = id.strip_prefix("x:")?;
    let (key, at) = match key.rsplit_once('#') {
        Some((k, i)) if v.rows.iter().any(|r| r.key == k && r.kind == "multiselect") => {
            (k, i.parse().ok())
        }
        _ => (key, None),
    };
    let r = v.rows.iter().find(|r| r.key == key && r.visible)?;
    Some((r, at))
}

impl Live {
    /// The settings page of this extension stands (its form was read and the route is asked for).
    pub(super) fn ext_form_ready(&self, params: &str) -> bool {
        let f = self.ext.form.borrow();
        f.as_ref()
            .is_some_and(|v| params.strip_prefix("ext:") == Some(v.id.as_str()))
    }
    /// The same for the page of an official extension, which is there without the host.
    pub(super) fn ext_page_ready(&self, params: &str) -> bool {
        self.ext_form_ready(params) || Live::parts_ext_ready(params)
    }
    /// Is the page of an extension's settings the one in front?
    pub(super) fn on_ext(&self) -> bool {
        let t = self.top();
        t.route == "properties" && self.ext_page_ready(&t.params)
    }
    /// The page is asked for: its place is not on top yet.
    pub(super) fn ext_form_open(&self, params: &str) {
        match super::parts::ext_params(params) {
            Some(id) => self.parts_ext_form(id),
            None => self.ext_form_show(),
        }
    }
    /// The route changed: a page that B cannot come back to is forgotten.
    pub(super) fn ext_form_off(&self) {
        let kept = |p: &Place| p.route == "properties" && self.ext_form_ready(&p.params);
        if !self.stack.borrow().iter().any(kept) {
            *self.ext.form.borrow_mut() = None;
        }
    }
    /// The text entry of this owner holds a key (it is shown as dots).
    /// Decided when the keyboard opened (`ext_press`), so a change of route cannot unmask the text.
    pub(super) fn ext_hides(&self, owner: &str) -> bool {
        !owner.is_empty() && *self.ext.hidden.borrow() == owner
    }

    pub(super) fn ext_form_show(&self) {
        if let Some(id) = self.on_part_ext() {
            self.parts_ext_form(id);
            return;
        }
        let form = {
            let f = self.ext.form.borrow();
            let Some(v) = f.as_ref() else { return };
            let mut l: Vec<Value> = vec![];
            for r in v.rows.iter().filter(|r| r.visible) {
                self.ext_rows(&mut l, r);
            }
            if v.has_secret {
                l.push(self.row(
                    KEYS_ROW,
                    "toggle",
                    "Store keys in a private file",
                    &[("flag", b(v.keys_in_file))],
                ));
            }
            self.made(
                "form",
                &[
                    ("id", s(&format!("properties:ext:{}", v.id))),
                    ("title", s(&v.name)),
                    (
                        "subtitle",
                        s(if v.summary.is_empty() {
                            "Settings"
                        } else {
                            &v.summary
                        }),
                    ),
                    ("footer", s(&v.keys_location)),
                    ("page-icons", rows(vec![s("")])),
                    ("pages", rows(vec![s("Settings")])),
                    ("page", n(0.0)),
                    ("page-ids", rows(vec![s("ext")])),
                    ("rows", rows(l)),
                    ("dirty", b(false)),
                    ("save-label", s("")),
                    ("can-save", b(false)),
                ],
            )
        };
        self.form_current(form);
    }

    /// The rows of one setting.
    fn ext_rows(&self, out: &mut Vec<Value>, r: &FormRow) {
        let id = format!("x:{}", r.key);
        let mut f: Vec<(&str, Value)> = vec![("help", s(&r.help))];
        if r.missing {
            f.push(("badge", s("needs a value")));
        }
        let text_of = |v: &serde_json::Value| v.as_str().unwrap_or("").to_string();
        match r.kind.as_str() {
            "section" => out.push(self.row(&id, "section", &r.label, &[])),
            "info" => {
                f.push(("text", s(&text_of(&r.value))));
                f.push(("enabled", b(false)));
                out.push(self.row(&id, "text", &r.label, &f));
            }
            "toggle" => {
                f.push(("flag", b(r.value.as_bool().unwrap_or(false))));
                out.push(self.row(&id, "toggle", &r.label, &f));
            }
            "select" => {
                let cur = text_of(&r.value);
                let l: Vec<(String, String)> = r
                    .options
                    .iter()
                    .map(|c| (c.value.clone(), c.label.clone()))
                    .collect();
                let at = l.iter().position(|c| c.0 == cur).unwrap_or(0);
                let shown = l.get(at).map(|c| c.1.clone()).unwrap_or_default();
                f.push(("choices", self.choices(&l)));
                f.push(("selected", n(at as f64)));
                f.push(("text", s(&shown)));
                out.push(self.row(&id, "choice", &r.label, &f));
            }
            "multiselect" => {
                out.push(self.row(&id, "section", &r.label, &[]));
                let on: Vec<&str> = r
                    .value
                    .as_array()
                    .map(|a| a.iter().filter_map(|v| v.as_str()).collect())
                    .unwrap_or_default();
                for (i, o) in r.options.iter().enumerate() {
                    out.push(self.row(
                        &format!("{id}#{i}"),
                        "toggle",
                        &o.label,
                        &[("flag", b(on.contains(&o.value.as_str())))],
                    ));
                }
            }
            "number" => {
                let t = r.value.as_f64().map(num_text).unwrap_or_default();
                let t = if r.unit.is_empty() || t.is_empty() {
                    t
                } else {
                    format!("{t} {}", r.unit)
                };
                f.push(("text", s(&t)));
                out.push(self.row(&id, "text", &r.label, &f));
            }
            "secret" => {
                f.push(("text", s(if r.secret_set { DOTS } else { "" })));
                out.push(self.row(&id, "text", &r.label, &f));
            }
            "button" => out.push(self.row(&id, "button", &r.label, &f)),
            _ => {
                f.push(("text", s(&text_of(&r.value))));
                out.push(self.row(&id, "text", &r.label, &f));
            }
        }
    }

    fn ext_form_id(&self) -> Option<String> {
        self.ext.form.borrow().as_ref().map(|v| v.id.clone())
    }

    /// A toggle changed.
    pub(super) fn ext_flag(self: &Rc<Live>, id: &str, on: bool) {
        let Some(x) = self.ext_form_id() else { return };
        if id == KEYS_ROW {
            self.ext_job(Job::KeysInFile(x, on));
            return;
        }
        let job = {
            let f = self.ext.form.borrow();
            let Some(v) = f.as_ref() else { return };
            match row_of(v, id) {
                Some((r, Some(at))) => Job::save(&x, &r.key, page::multi_toggle(r, at, on)),
                Some((r, None)) if r.kind == "toggle" => {
                    Job::save(&x, &r.key, serde_json::json!(on))
                }
                _ => return,
            }
        };
        self.ext_job(job);
    }

    /// A choice was made.
    pub(super) fn ext_choose(self: &Rc<Live>, id: &str, i: usize) {
        let Some(x) = self.ext_form_id() else { return };
        let job = {
            let f = self.ext.form.borrow();
            let Some(v) = f.as_ref() else { return };
            let Some((r, None)) = row_of(v, id) else {
                return;
            };
            let Some(o) = r.options.get(i).filter(|_| r.kind == "select") else {
                return;
            };
            Job::save(&x, &r.key, serde_json::json!(o.value))
        };
        self.ext_job(job);
    }

    /// Left and right on a row.
    pub(super) fn ext_step(self: &Rc<Live>, id: &str, d: f64) {
        let Some(x) = self.ext_form_id() else { return };
        let job = {
            let f = self.ext.form.borrow();
            let Some(v) = f.as_ref() else { return };
            let Some((r, None)) = row_of(v, id) else {
                return;
            };
            match r.kind.as_str() {
                "select" if !r.options.is_empty() => {
                    let cur = r
                        .options
                        .iter()
                        .position(|o| r.value.as_str() == Some(o.value.as_str()))
                        .unwrap_or(0) as i64;
                    let k = r.options.len() as i64;
                    let at = (cur + d as i64).rem_euclid(k) as usize;
                    Job::save(&x, &r.key, serde_json::json!(r.options[at].value))
                }
                "number" => {
                    let min = r.min.unwrap_or(0.0);
                    let max = r.max.unwrap_or(1_000_000.0).max(min);
                    let step = r.step.filter(|s| *s > 0.0).unwrap_or(1.0);
                    let now = r.value.as_f64().unwrap_or(min);
                    let v = (now + step * d).clamp(min, max);
                    Job::save(&x, &r.key, page::number_json(v as f32))
                }
                _ => return,
            }
        };
        self.sound("list-click");
        self.ext_job(job);
    }

    /// A row was pressed: a button runs, a text opens the keyboard, a toggle or a choice turns.
    pub(super) fn ext_press(self: &Rc<Live>, id: &str) {
        if self.on_part_ext().is_some() {
            self.parts_press(id);
            return;
        }
        let Some(x) = self.ext_form_id() else { return };
        if id == KEYS_ROW {
            let on = self
                .ext
                .form
                .borrow()
                .as_ref()
                .is_some_and(|v| !v.keys_in_file);
            self.ext_flag(id, on);
            return;
        }
        enum Do {
            Press(String),
            Flip(bool),
            Turn,
            Type(String, String, String, bool),
        }
        let act = {
            let f = self.ext.form.borrow();
            let Some(v) = f.as_ref() else { return };
            let Some((r, at)) = row_of(v, id) else { return };
            match (r.kind.as_str(), at) {
                (_, Some(i)) => Do::Flip(!r.value.as_array().is_some_and(|a| {
                    r.options
                        .get(i)
                        .is_some_and(|o| a.iter().any(|x| x.as_str() == Some(o.value.as_str())))
                })),
                ("toggle", _) => Do::Flip(!r.value.as_bool().unwrap_or(false)),
                ("button", _) => Do::Press(r.key.clone()),
                ("select", _) => Do::Turn,
                ("section" | "info" | "multiselect", _) => return,
                (k, _) => {
                    // a key is not shown: it is entered anew
                    let start = match k {
                        "secret" => String::new(),
                        "number" => r.value.as_f64().map(num_text).unwrap_or_default(),
                        _ => r.value.as_str().unwrap_or("").to_string(),
                    };
                    // the placeholder is the hint of the keyboard; the help line when there is none
                    let hint = if r.placeholder.is_empty() {
                        r.help.clone()
                    } else {
                        r.placeholder.clone()
                    };
                    Do::Type(r.label.clone(), hint, start, k == "secret")
                }
            }
        };
        match act {
            Do::Press(key) => self.ext_job(Job::Press(x, key)),
            Do::Flip(on) => self.ext_flag(id, on),
            Do::Turn => self.ext_step(id, 1.0),
            Do::Type(title, hint, start, hidden) => {
                let v: Vec<char> = start.chars().collect();
                *self.ext.hidden.borrow_mut() = if hidden {
                    format!("form:{id}")
                } else {
                    String::new()
                };
                self.put("TextEntry", "title", s(&title));
                self.put("TextEntry", "hint", s(&hint));
                self.type_in(
                    "text-entry",
                    Entry {
                        owner: format!("form:{id}"),
                        cursor: v.len(),
                        value: v,
                        shift: false,
                        page: "alpha",
                    },
                );
            }
        }
    }

    /// The keyboard of a text row is done: the value is saved (a command is asked about first). `Err` keeps the keyboard open.
    pub(super) fn ext_typed(self: &Rc<Live>, id: &str, v: &str) -> Result<(), String> {
        let Some(x) = self.ext_form_id() else {
            return Ok(());
        };
        let job = {
            let f = self.ext.form.borrow();
            let Some(form) = f.as_ref() else {
                return Ok(());
            };
            let Some((r, None)) = row_of(form, id.strip_prefix("form:").unwrap_or(id)) else {
                return Ok(());
            };
            match r.kind.as_str() {
                "number" => {
                    let t = v.trim();
                    let n: f64 = t.parse().map_err(|_| "Type a number.".to_string())?;
                    if !n.is_finite() {
                        return Err("Type a number.".into());
                    }
                    Job::save(&x, &r.key, serde_json::json!(n))
                }
                "secret" => Job::save(&x, &r.key, serde_json::json!(v)),
                // typed text is kept as typed (the Hub did not trim either)
                _ => Job::save(&x, &r.key, serde_json::json!(v)),
            }
        };
        self.ext_job(job);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lco_ext::manifest::Choice;

    fn row(key: &str, kind: &str, visible: bool) -> FormRow {
        FormRow {
            key: key.into(),
            kind: kind.into(),
            label: key.into(),
            help: String::new(),
            value: serde_json::Value::Null,
            secret_set: false,
            options: vec![Choice {
                value: "a".into(),
                label: "A".into(),
            }],
            min: None,
            max: None,
            step: None,
            unit: String::new(),
            placeholder: String::new(),
            required: false,
            visible,
            missing: false,
            asks_confirm: false,
        }
    }
    fn view(rows: Vec<FormRow>) -> SettingsView {
        SettingsView {
            id: "t".into(),
            name: "T".into(),
            summary: String::new(),
            rows,
            has_secret: false,
            keys_in_file: false,
            keys_location: String::new(),
        }
    }

    #[test]
    fn a_row_id_names_a_visible_row_and_a_multiselect_option() {
        let v = view(vec![
            row("greeting", "text", true),
            row("hidden", "text", false),
            row("regions", "multiselect", true),
            row("a#b", "text", true),
        ]);
        assert_eq!(row_of(&v, "x:greeting").map(|r| r.1), Some(None));
        assert!(row_of(&v, "x:hidden").is_none());
        assert!(row_of(&v, "x:nope").is_none());
        assert!(row_of(&v, "greeting").is_none());
        let (r, at) = row_of(&v, "x:regions#0").unwrap();
        assert_eq!((r.key.as_str(), at), ("regions", Some(0)));
        // a key with a # of its own that is not a multiselect stays a plain key
        assert_eq!(
            row_of(&v, "x:a#b").map(|r| r.0.key.clone()),
            Some("a#b".into())
        );
    }

    #[test]
    fn numbers_are_short() {
        assert_eq!(num_text(3.0), "3");
        assert_eq!(num_text(0.3), "0.3");
    }
}
