//! Declarative forms: Settings, Properties, extension settings and theme parameters are all a
//! [`FormState`] that renders to the `Form` of the API. Editing logic (clamping, stepping,
//! visibility rules, dirty tracking, reset, secrets) lives here, so no theme needs custom UI and
//! every theme edits a form the same way.

use super::mirror::{Choice, Form, FormRow, Pair};
use std::collections::HashSet;

/// A row value.
#[derive(Debug, Clone, PartialEq)]
pub enum Val {
    /// toggle
    Flag(bool),
    /// number, slider
    Num(f32),
    /// text, path, color, secret (a secret holds `Text("")` while saved, and the typed text while
    /// a new value waits for `save`; the exposed row only shows `secret_set`)
    Text(String),
    /// index of the chosen choice
    Sel(i32),
    /// checked state per choice
    Multi(Vec<bool>),
    /// the game's own entries of a `pairs` row (6.2 env, runner overrides), name and real value
    /// in the file's order; an empty value switches an inherited entry off. The real value of a
    /// secret-looking name is held here only: the exposed `Pair` never carries it (D40)
    Pairs(Vec<(String, String)>),
    /// section, info, button, link: no value
    None,
}

/// A rule hiding a row unless another row has this value (`visible_if` of settings manifests).
#[derive(Debug, Clone, PartialEq)]
pub struct VisibleIf {
    /// The row that decides.
    pub row: String,
    /// The value it must have (for a choice row: the id of the chosen choice, as `Text`).
    pub equals: Val,
}

/// Validation of text rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Rule {
    /// Anything.
    #[default]
    None,
    /// At least one non-blank character.
    NonEmpty,
}

#[derive(Debug, Clone)]
struct Row {
    spec: FormRow,
    page: usize,
    saved: Val,
    cur: Val,
    visible_if: Option<VisibleIf>,
    rule: Rule,
    /// Secret rows: was a value stored at the last save (what `revert` goes back to)?
    saved_set: bool,
    /// The row has no value of its own (phase 4 spec 6.2, R1-3): an Organize row that is unknown
    /// (`FormRow.unset`), or a Lutris row the game file does not hold (it shows the inherited
    /// value, `FormRow.inherited`). X sets it; any edit clears it.
    cleared: bool,
    saved_cleared: bool,
    /// An Organize row: cleared means unknown (an em dash), not inherited.
    org: bool,
    /// A text row that takes a date (6.12 custom date fields): the keyboard opens with the date
    /// layout and checks the value. The row's kind stays "text" for the theme.
    date: bool,
    /// A `pairs` row: the inherited entries (name, value, source), read-only (6.2).
    inh: Vec<(String, String, String)>,
}

/// A change the owner has to apply (write to config, tell the extension, store the secret...).
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    /// The row.
    pub row: String,
    /// The new value. For secrets the text, once, on its way to the secret store.
    pub value: Val,
}

/// The rows of a save as they were sent (`FormState::sent`, `mark_written`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sent(Vec<(String, Val, bool)>);

impl Sent {
    /// The row ids.
    #[cfg(any(test, feature = "test-support"))]
    pub fn ids(&self) -> Vec<String> {
        self.0.iter().map(|(id, ..)| id.clone()).collect()
    }

    /// How many rows.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether there are no rows.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// A form being edited.
#[derive(Debug, Clone, Default)]
pub struct FormState {
    id: String,
    title: String,
    subtitle: String,
    footer: String,
    pages: Vec<String>,
    page: usize,
    rows: Vec<Row>,
    /// why the last `save()` saved nothing (read once with `take_refusal`)
    refused: Option<String>,
    /// `Form.page-ids`, parallel to `pages` (6.2: Rust owns the current page by id)
    page_ids: Vec<String>,
    /// Save is off (`Form.can-save` false) while the game runs or a save is on its way (6.2).
    save_blocked: bool,
    /// Every row refuses edits and is drawn greyed (6.2: "While saving the form is read-only").
    read_only: bool,
}

/// Format a number the way a stepper shows it ("12", "1.5", "0.25").
pub fn format_num(v: f32, step: f32, unit: &str) -> String {
    let s = if step >= 1.0 || (v - v.round()).abs() < 1e-4 && step.fract() == 0.0 {
        format!("{}", v.round() as i64)
    } else {
        let t = format!("{v:.2}");
        t.trim_end_matches('0').trim_end_matches('.').to_string()
    };
    if unit.is_empty() {
        s
    } else {
        format!("{s}{unit}")
    }
}

impl FormState {
    /// A form with pages (empty = a single unnamed page).
    pub fn new(id: &str, title: &str, pages: &[&str]) -> FormState {
        FormState {
            id: id.into(),
            title: title.into(),
            pages: pages.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        }
    }

    /// Subtitle and footnote.
    pub fn with_texts(mut self, subtitle: &str, footer: &str) -> FormState {
        self.subtitle = subtitle.into();
        self.footer = footer.into();
        self
    }

    fn push(
        &mut self,
        page: usize,
        mut spec: FormRow,
        val: Val,
        vis: Option<VisibleIf>,
        rule: Rule,
    ) -> &mut FormState {
        spec.enabled = true;
        spec.visible = true;
        spec.selected = -1;
        self.rows.push(Row {
            spec,
            page,
            saved: val.clone(),
            cur: val,
            visible_if: vis,
            rule,
            saved_set: false,
            cleared: false,
            saved_cleared: false,
            org: false,
            date: false,
            inh: Vec::new(),
        });
        if let Some(r) = self.rows.last_mut() {
            r.saved_set = r.spec.secret_set;
        }
        self
    }

    /// A heading row.
    pub fn section(&mut self, page: usize, id: &str, label: &str) -> &mut FormState {
        self.push(
            page,
            FormRow {
                id: id.into(),
                kind: "section".into(),
                label: label.into(),
                ..Default::default()
            },
            Val::None,
            None,
            Rule::None,
        )
    }

    /// An info text row.
    pub fn info(&mut self, page: usize, id: &str, text: &str) -> &mut FormState {
        self.push(
            page,
            FormRow {
                id: id.into(),
                kind: "info".into(),
                label: text.into(),
                ..Default::default()
            },
            Val::None,
            None,
            Rule::None,
        )
    }

    /// A toggle.
    pub fn toggle(&mut self, page: usize, id: &str, label: &str, on: bool) -> &mut FormState {
        self.push(
            page,
            FormRow {
                id: id.into(),
                kind: "toggle".into(),
                label: label.into(),
                flag: on,
                ..Default::default()
            },
            Val::Flag(on),
            None,
            Rule::None,
        )
    }

    /// A one-of-many row.
    pub fn choice(
        &mut self,
        page: usize,
        id: &str,
        label: &str,
        choices: &[(&str, &str)],
        selected: usize,
    ) -> &mut FormState {
        let sel = selected.min(choices.len().saturating_sub(1)) as i32;
        let cs: Vec<Choice> = choices
            .iter()
            .enumerate()
            .map(|(i, (cid, cl))| Choice {
                checked: i as i32 == sel,
                ..Choice::new(cid, cl)
            })
            .collect();
        let text = cs
            .get(sel as usize)
            .map(|c| c.label.clone())
            .unwrap_or_default();
        let sel = if cs.is_empty() { -1 } else { sel };
        self.push(
            page,
            FormRow {
                id: id.into(),
                kind: "choice".into(),
                label: label.into(),
                choices: cs,
                text,
                ..Default::default()
            },
            Val::Sel(sel),
            None,
            Rule::None,
        );
        let r = self.rows.last_mut().expect("just pushed");
        r.spec.selected = sel;
        self
    }

    /// A many-of-many row.
    pub fn multichoice(
        &mut self,
        page: usize,
        id: &str,
        label: &str,
        choices: &[(&str, &str, bool)],
    ) -> &mut FormState {
        let cs: Vec<Choice> = choices
            .iter()
            .map(|(cid, cl, on)| Choice {
                checked: *on,
                ..Choice::new(cid, cl)
            })
            .collect();
        let val = Val::Multi(cs.iter().map(|c| c.checked).collect());
        self.push(
            page,
            FormRow {
                id: id.into(),
                kind: "multichoice".into(),
                label: label.into(),
                choices: cs,
                ..Default::default()
            },
            val,
            None,
            Rule::None,
        );
        let r = self.rows.last_mut().expect("just pushed");
        r.spec.text = multi_text(&r.spec.choices);
        self
    }

    /// A stepper (`slider = false`) or slider.
    #[allow(clippy::too_many_arguments)]
    pub fn number(
        &mut self,
        page: usize,
        id: &str,
        label: &str,
        slider: bool,
        value: f32,
        min: f32,
        max: f32,
        step: f32,
        unit: &str,
    ) -> &mut FormState {
        let (min, max) = bounds(min, max);
        let v = if value.is_finite() {
            value.clamp(min, max)
        } else {
            min
        };
        self.push(
            page,
            FormRow {
                id: id.into(),
                kind: if slider { "slider" } else { "number" }.into(),
                label: label.into(),
                num: v,
                min,
                max,
                step,
                unit: unit.into(),
                text: format_num(v, step, unit),
                ..Default::default()
            },
            Val::Num(v),
            None,
            Rule::None,
        )
    }

    /// A text-like row: `kind` is `text`, `path` or `color`.
    #[allow(clippy::too_many_arguments)]
    pub fn text(
        &mut self,
        page: usize,
        id: &str,
        label: &str,
        kind: &str,
        value: &str,
        placeholder: &str,
        rule: Rule,
    ) -> &mut FormState {
        self.push(
            page,
            FormRow {
                id: id.into(),
                kind: kind.into(),
                label: label.into(),
                text: value.into(),
                placeholder: placeholder.into(),
                ..Default::default()
            },
            Val::Text(value.into()),
            None,
            rule,
        )
    }

    /// A secret row: only whether a value is stored is shown.
    pub fn secret(&mut self, page: usize, id: &str, label: &str, is_set: bool) -> &mut FormState {
        self.push(
            page,
            FormRow {
                id: id.into(),
                kind: "secret".into(),
                label: label.into(),
                secret_set: is_set,
                ..Default::default()
            },
            Val::Text(String::new()),
            None,
            Rule::NonEmpty,
        )
    }

    /// A `pairs` row (6.2: `system.env`, `runner.overrides`): the game's own entries (editable;
    /// a secret-looking name's value is never shown) and the inherited ones (read-only, with
    /// their source). Each `Pair.id` is `<row>/<name>`, so a late update keeps every id.
    pub fn pairs(
        &mut self,
        page: usize,
        id: &str,
        label: &str,
        own: Vec<(String, String)>,
        inherited: Vec<(String, String, String)>,
    ) -> &mut FormState {
        self.push(
            page,
            FormRow {
                id: id.into(),
                kind: "pairs".into(),
                label: label.into(),
                ..Default::default()
            },
            Val::Pairs(own),
            None,
            Rule::None,
        );
        if let Some(r) = self.rows.last_mut() {
            r.inh = inherited;
            Self::sync_spec(r);
        }
        self
    }

    /// The name of the pair `pair_id` of the `pairs` row `row` and whether it is inherited (the
    /// game's own entry wins over an inherited one of the same name). None: no such pair.
    pub fn pair_of(&self, row: &str, pair_id: &str) -> Option<(String, bool)> {
        let r = self
            .rows
            .iter()
            .find(|r| r.spec.id == row && base_kind(&r.spec.kind) == "pairs")?;
        let p = r.spec.pairs.iter().find(|p| p.id == pair_id)?;
        Some((p.key.clone(), p.inherited))
    }

    /// The text an entry of the pair `name` starts with: the game's own value, else the inherited
    /// one; empty for a secret-looking name (its value never leaves the form, D40).
    pub fn pair_text(&self, row: &str, name: &str) -> Option<String> {
        let r = self
            .rows
            .iter()
            .find(|r| r.spec.id == row && base_kind(&r.spec.kind) == "pairs")?;
        if lco_core::mask::is_secret_name(name) {
            return Some(String::new());
        }
        let Val::Pairs(own) = &r.cur else {
            return None;
        };
        own.iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.clone())
            .or_else(|| {
                r.inh
                    .iter()
                    .find(|(k, ..)| k == name)
                    .map(|(_, v, _)| v.clone())
            })
    }

    /// Does the game's own list of `row` hold `name` with a value that is not empty?
    pub fn pair_own_set(&self, row: &str, name: &str) -> bool {
        self.rows.iter().find(|r| r.spec.id == row).is_some_and(|r| {
            matches!(&r.cur, Val::Pairs(own) if own.iter().any(|(k, v)| k == name && !v.is_empty()))
        })
    }

    /// Does the game's own list of `row` hold `name`?
    pub fn pair_is_own(&self, row: &str, name: &str) -> bool {
        self.rows.iter().find(|r| r.spec.id == row).is_some_and(
            |r| matches!(&r.cur, Val::Pairs(own) if own.iter().any(|(k, _)| k == name)),
        )
    }

    /// The inherited value of `name` in `row`, if any.
    pub fn pair_inherited(&self, row: &str, name: &str) -> Option<String> {
        self.rows
            .iter()
            .find(|r| r.spec.id == row)?
            .inh
            .iter()
            .find(|(k, ..)| k == name)
            .map(|(_, v, _)| v.clone())
    }

    /// Set the game's own entry `name` of a `pairs` row (an edit, Add variable, Override here
    /// with the inherited value, Disable here with ""). A new name goes last.
    pub fn pair_set(&mut self, row: &str, name: &str, value: &str) -> Option<Change> {
        let r = self.find(row)?;
        if base_kind(&r.spec.kind) != "pairs" || !r.spec.enabled || name.is_empty() {
            return None;
        }
        let Val::Pairs(own) = &mut r.cur else {
            return None;
        };
        match own.iter_mut().find(|(k, _)| k == name) {
            Some((_, v)) => *v = value.to_string(),
            None => own.push((name.to_string(), value.to_string())),
        }
        Self::sync_spec(r);
        Some(Change {
            row: row.into(),
            value: r.cur.clone(),
        })
    }

    /// Remove the game's own entry `name` (the inherited one, if any, shows again).
    pub fn pair_remove(&mut self, row: &str, name: &str) -> Option<Change> {
        let r = self.find(row)?;
        if base_kind(&r.spec.kind) != "pairs" || !r.spec.enabled {
            return None;
        }
        let Val::Pairs(own) = &mut r.cur else {
            return None;
        };
        let at = own.iter().position(|(k, _)| k == name)?;
        own.remove(at);
        Self::sync_spec(r);
        Some(Change {
            row: row.into(),
            value: r.cur.clone(),
        })
    }

    /// Rename the game's own entry `old` to `new` (its place and value kept). Err when `new` is
    /// another own entry already.
    pub fn pair_rename(
        &mut self,
        row: &str,
        old: &str,
        new: &str,
    ) -> Result<Option<Change>, String> {
        let Some(r) = self.find(row) else {
            return Ok(None);
        };
        if base_kind(&r.spec.kind) != "pairs" || !r.spec.enabled {
            return Ok(None);
        }
        let Val::Pairs(own) = &mut r.cur else {
            return Ok(None);
        };
        if old == new {
            return Ok(None);
        }
        if own.iter().any(|(k, _)| k == new) {
            return Err("A variable with that name exists".into());
        }
        let Some(p) = own.iter_mut().find(|(k, _)| k == old) else {
            return Ok(None);
        };
        p.0 = new.to_string();
        Self::sync_spec(r);
        Ok(Some(Change {
            row: row.into(),
            value: r.cur.clone(),
        }))
    }

    /// A button row.
    pub fn button(&mut self, page: usize, id: &str, label: &str, danger: bool) -> &mut FormState {
        self.push(
            page,
            FormRow {
                id: id.into(),
                kind: "button".into(),
                label: label.into(),
                danger,
                ..Default::default()
            },
            Val::None,
            None,
            Rule::None,
        )
    }

    /// A link row that opens a route.
    pub fn link(&mut self, page: usize, id: &str, label: &str, route: &str) -> &mut FormState {
        self.push(
            page,
            FormRow {
                id: id.into(),
                kind: "link".into(),
                label: label.into(),
                route: route.into(),
                ..Default::default()
            },
            Val::None,
            None,
            Rule::None,
        )
    }

    /// Help text and badge of the last row.
    pub fn annotate(&mut self, help: &str, badge: &str) -> &mut FormState {
        if let Some(r) = self.rows.last_mut() {
            r.spec.help = help.into();
            r.spec.badge = badge.into();
        }
        self
    }

    /// Hide the last row unless `other` has `equals`.
    #[cfg(any(test, feature = "test-support"))]
    pub fn visible_if(&mut self, other: &str, equals: Val) -> &mut FormState {
        if let Some(r) = self.rows.last_mut() {
            r.visible_if = Some(VisibleIf {
                row: other.into(),
                equals,
            });
        }
        self
    }

    /// Grey out the last row.
    #[cfg(any(test, feature = "test-support"))]
    pub fn disabled(&mut self) -> &mut FormState {
        if let Some(r) = self.rows.last_mut() {
            r.spec.enabled = false;
        }
        self
    }

    /// The last row is a Lutris option the game file may not hold (6.2): where the inherited
    /// value comes from (`runner`, `system`, `default`), its text, and whether the file holds
    /// none (then the row shows the inherited value until it is edited).
    pub fn inherit(&mut self, from: &str, default_text: &str, inherited: bool) -> &mut FormState {
        if let Some(r) = self.rows.last_mut() {
            r.spec.inherited_from = from.into();
            r.spec.default_text = default_text.into();
            r.cleared = inherited;
            r.saved_cleared = inherited;
        }
        self
    }

    /// The last row is an Organize row (6.2, R1-3): `unset` means its value is unknown; X clears
    /// it to unknown again.
    pub fn organize(&mut self, unset: bool) -> &mut FormState {
        if let Some(r) = self.rows.last_mut() {
            r.org = true;
            r.cleared = unset;
            r.saved_cleared = unset;
        }
        self
    }

    /// The last row has the 1.2 kind `kind` (`rating`, `status`, `tags`, `longtext`; 7.1): the
    /// theme sees it, the form edits it like its [`base_kind`].
    pub fn kind_12(&mut self, kind: &str) -> &mut FormState {
        if let Some(r) = self.rows.last_mut() {
            debug_assert_ne!(base_kind(kind), kind, "{kind} is not a 1.2 kind");
            r.spec.kind = kind.into();
        }
        self
    }

    /// The last row takes a date (YYYY, YYYY-MM or YYYY-MM-DD, 6.12): the keyboard opens with the
    /// date layout.
    pub fn date(&mut self) -> &mut FormState {
        if let Some(r) = self.rows.last_mut() {
            r.date = true;
        }
        self
    }

    /// The page ids, parallel to the pages (`Form.page-ids`, 6.2).
    pub fn with_page_ids(mut self, ids: &[&str]) -> FormState {
        self.page_ids = ids.iter().map(|s| s.to_string()).collect();
        self
    }

    /// The id of the current page ("" for a form without page ids).
    pub fn page_id(&self) -> &str {
        self.page_ids
            .get(self.page)
            .map(String::as_str)
            .unwrap_or("")
    }

    /// `Forms.set-page-id`: go to the page with this id; an unknown id is ignored.
    pub fn set_page_id(&mut self, id: &str) -> bool {
        // 1.21: ">" and "<" step one page, clamped, no wrap
        if id == ">" || id == "<" {
            let d = if id == ">" { 1 } else { -1 };
            return match lco_core::ui_words::form_shift_page(self.page as i32, self.pages.len(), d)
            {
                Some(i) => {
                    self.page = i;
                    true
                }
                None => false,
            };
        }
        match self.page_ids.iter().position(|p| p == id) {
            Some(i) => {
                self.page = i;
                true
            }
            None => false,
        }
    }

    /// X on a row of the Properties form (6.2): a Lutris row goes back to inherited (its key is
    /// removed at Save), an Organize row to unknown. Only in the form: the row turns dirty and
    /// nothing is written until Save. None when there is nothing to clear.
    pub fn clear_row(&mut self, id: &str) -> Option<Change> {
        let r = self.find(id)?;
        if !r.spec.enabled
            || r.cleared
            || matches!(
                base_kind(&r.spec.kind),
                "info" | "section" | "pairs" | "readonly" | "button" | "link"
            )
        {
            return None;
        }
        r.cleared = true;
        r.spec.error.clear();
        Some(Change {
            row: id.into(),
            value: Val::None,
        })
    }

    /// Does a row have a value of its own to clear (the hint "X Reset" shows only then)?
    #[cfg(any(test, feature = "test-support"))]
    pub fn can_clear(&self, id: &str) -> bool {
        self.rows.iter().find(|r| r.spec.id == id).is_some_and(|r| {
            !r.cleared
                && r.spec.enabled
                && !matches!(
                    base_kind(&r.spec.kind),
                    "info" | "section" | "pairs" | "readonly" | "button" | "link"
                )
        })
    }

    /// The rows a save would write, without changing anything (6.2, D83 `Form::changes`): each
    /// dirty row's id and new value; `None` for a cleared row (a Lutris key to remove, an
    /// Organize value back to unknown). A choice reports its choice id.
    pub fn changes(&self) -> Vec<(String, Option<Val>)> {
        self.rows
            .iter()
            .filter(|r| Self::row_dirty(r))
            .map(|r| {
                let v = if r.cleared {
                    None
                } else {
                    self.value_of(&r.spec.id)
                };
                (r.spec.id.clone(), v)
            })
            .collect()
    }

    /// The rows the writer actually wrote are clean now (6.2, D83 `Form::mark_saved`); every
    /// other row keeps its edit.
    #[cfg(any(test, feature = "test-support"))]
    pub fn mark_saved(&mut self, ids: &[String]) {
        for r in self.rows.iter_mut().filter(|r| ids.contains(&r.spec.id)) {
            r.saved = r.cur.clone();
            r.saved_cleared = r.cleared;
        }
    }

    /// How many rows are dirty, on every page (`Save (3 changes)`, 6.2).
    pub fn dirty_count(&self) -> usize {
        self.rows.iter().filter(|r| Self::row_dirty(r)).count()
    }

    /// The footer line (6.2: the error first, then the notices).
    pub fn set_footer(&mut self, text: &str) {
        self.footer = text.into();
    }

    /// The row to edit; none while the form is read-only (a save on its way, 6.2).
    fn find(&mut self, id: &str) -> Option<&mut Row> {
        if self.read_only {
            return None;
        }
        self.rows.iter_mut().find(|r| r.spec.id == id)
    }

    fn value_of(&self, id: &str) -> Option<Val> {
        let r = self.rows.iter().find(|r| r.spec.id == id)?;
        Some(match (&r.cur, base_kind(&r.spec.kind)) {
            (Val::Sel(i), "choice") => Val::Text(
                r.spec
                    .choices
                    .get(*i as usize)
                    .map(|c| c.id.clone())
                    .unwrap_or_default(),
            ),
            (v, _) => v.clone(),
        })
    }

    fn is_visible(&self, r: &Row) -> bool {
        match &r.visible_if {
            None => true,
            Some(v) => self.value_of(&v.row).is_some_and(|cur| cur == v.equals),
        }
    }

    /// The current value of a row (a choice reports the chosen choice's id).
    pub fn get(&self, id: &str) -> Option<Val> {
        self.value_of(id)
    }

    /// Switch page; out of range is ignored.
    pub fn set_page(&mut self, page: i32) {
        if page >= 0 && (page as usize) < self.pages.len().max(1) {
            self.page = page as usize;
        }
    }

    /// Current page index.
    pub fn page(&self) -> usize {
        self.page
    }

    /// Toggle or set a flag.
    pub fn set_flag(&mut self, id: &str, on: bool) -> Option<Change> {
        let r = self.find(id)?;
        if base_kind(&r.spec.kind) != "toggle" || !r.spec.enabled {
            return None;
        }
        r.cur = Val::Flag(on);
        r.spec.flag = on;
        r.cleared = false;
        Some(Change {
            row: id.into(),
            value: Val::Flag(on),
        })
    }

    /// Set a number or slider value: clamped to min/max and snapped to `step`.
    pub fn set_num(&mut self, id: &str, v: f32) -> Option<Change> {
        let r = self.find(id)?;
        if !matches!(base_kind(&r.spec.kind), "number" | "slider")
            || !r.spec.enabled
            || !v.is_finite()
        {
            return None;
        }
        let mut n = v;
        if r.spec.step > 0.0 {
            n = r.spec.min + ((n - r.spec.min) / r.spec.step).round() * r.spec.step;
        }
        // the bounds were made sane when the row was built, but a row struct can be edited
        let (lo, hi) = bounds(r.spec.min, r.spec.max);
        let n = n.clamp(lo, hi);
        r.cur = Val::Num(n);
        r.spec.num = n;
        r.spec.text = format_num(n, r.spec.step, &r.spec.unit);
        r.cleared = false;
        Some(Change {
            row: id.into(),
            value: Val::Num(n),
        })
    }

    /// Choose by index.
    pub fn choose(&mut self, id: &str, index: i32) -> Option<Change> {
        let r = self.find(id)?;
        if base_kind(&r.spec.kind) != "choice"
            || !r.spec.enabled
            || index < 0
            || index as usize >= r.spec.choices.len()
            || !r.spec.choices[index as usize].enabled
        {
            return None;
        }
        for (i, c) in r.spec.choices.iter_mut().enumerate() {
            c.checked = i as i32 == index;
        }
        r.spec.selected = index;
        r.spec.text = r.spec.choices[index as usize].label.clone();
        r.cur = Val::Sel(index);
        r.cleared = false;
        Some(Change {
            row: id.into(),
            value: Val::Text(r.spec.choices[index as usize].id.clone()),
        })
    }

    /// Choose by `Choice.id` (1.11): the index of the choice of that id, or nothing when the row has none.
    pub fn choose_id(&mut self, id: &str, choice: &str) -> Option<Change> {
        let index = self.choice_index(id, choice)?;
        self.choose(id, index)
    }

    /// Flip one entry of a multichoice row by `Choice.id` (1.11).
    pub fn toggle_id(&mut self, id: &str, choice: &str) -> Option<Change> {
        let index = self.choice_index(id, choice)?;
        self.toggle_choice(id, index)
    }

    fn choice_index(&mut self, id: &str, choice: &str) -> Option<i32> {
        let r = self.find(id)?;
        r.spec
            .choices
            .iter()
            .position(|c| c.id == choice)
            .map(|i| i as i32)
    }

    /// Flip one entry of a multichoice row.
    pub fn toggle_choice(&mut self, id: &str, index: i32) -> Option<Change> {
        let r = self.find(id)?;
        if base_kind(&r.spec.kind) != "multichoice"
            || !r.spec.enabled
            || index < 0
            || index as usize >= r.spec.choices.len()
        {
            return None;
        }
        let c = &mut r.spec.choices[index as usize];
        c.checked = !c.checked;
        r.cur = Val::Multi(r.spec.choices.iter().map(|c| c.checked).collect());
        r.spec.text = multi_text(&r.spec.choices);
        r.cleared = false;
        Some(Change {
            row: id.into(),
            value: r.cur.clone(),
        })
    }

    /// -1 or +1: on a number or slider a step, on a choice the neighbour (wrapping), on a toggle
    /// a flip.
    pub fn step(&mut self, id: &str, dir: i32) -> Option<Change> {
        let dir = dir.signum();
        if dir == 0 {
            return None;
        }
        if let Some(r) = self.rows.iter().find(|r| r.spec.id == id)
            && r.org
            && r.cleared
            && matches!(base_kind(&r.spec.kind), "number" | "slider" | "rating")
        {
            // an unknown rating: Right sets the first step, Left the minimum (0 is a real value
            // only when the user chose it, 6.2); a custom number whose range holds 0 starts
            // there, not at its far minimum (6.12)
            let base = if r.spec.min <= 0.0 && r.spec.max >= 0.0 {
                0.0
            } else {
                r.spec.min
            };
            let first = if dir > 0 {
                base + r.spec.step.max(1.0)
            } else {
                base
            };
            return self.set_num(id, first);
        }
        let (kind, num, step, n, sel, flag) = {
            let r = self.rows.iter().find(|r| r.spec.id == id)?;
            (
                r.spec.kind.clone(),
                r.spec.num,
                if r.spec.step > 0.0 { r.spec.step } else { 1.0 },
                r.spec.choices.len() as i32,
                r.spec.selected,
                r.spec.flag,
            )
        };
        match kind.as_str() {
            "number" | "slider" => self.set_num(id, num + step * dir as f32),
            "choice" if n > 0 => {
                // skip disabled choices, wrapping
                let mut i = sel;
                for _ in 0..n {
                    i = (i + dir).rem_euclid(n);
                    if self.rows.iter().find(|r| r.spec.id == id)?.spec.choices[i as usize].enabled
                    {
                        return self.choose(id, i);
                    }
                }
                None
            }
            "toggle" => self.set_flag(id, !flag),
            _ => None,
        }
    }

    /// A text row got a new value from the keyboard (the owner applies it). A rule failure
    /// sets the row's error and returns `None`. For a secret row the value goes to the owner in
    /// the change and the row only records that one is set.
    pub fn commit_text(&mut self, id: &str, value: &str) -> Option<Change> {
        let r = self.find(id)?;
        if !matches!(
            base_kind(&r.spec.kind),
            "text" | "path" | "color" | "secret"
        ) || !r.spec.enabled
        {
            return None;
        }
        if r.rule == Rule::NonEmpty && value.trim().is_empty() {
            r.spec.error = "This cannot be empty".into();
            return None;
        }
        r.spec.error.clear();
        if base_kind(&r.spec.kind) == "secret" {
            // The owner applies it at once (the hub stores it) and this is the only time it is
            // handed over: the row keeps nothing, only the fact that one is set.
            r.spec.secret_set = true;
            r.saved_set = true;
            r.cur = Val::Text(String::new());
            r.saved = Val::Text(String::new());
            return Some(Change {
                row: id.into(),
                value: Val::Text(value.into()),
            });
        }
        r.cur = Val::Text(value.into());
        r.spec.text = value.into();
        r.cleared = false;
        Some(Change {
            row: id.into(),
            value: Val::Text(value.into()),
        })
    }

    /// A number typed on the keyboard (text-entry owner `form:<id>` of a number row): parsed,
    /// snapped and clamped by `set_num`. Text that is not a finite number sets the row's error
    /// and returns `None`.
    pub fn commit_number(&mut self, id: &str, text: &str) -> Option<Change> {
        let r = self.find(id)?;
        // the unit is part of the display text ("1.25x"): accept it back
        let t = text.trim();
        let t = if r.spec.unit.is_empty() {
            t
        } else {
            t.strip_suffix(r.spec.unit.as_str()).unwrap_or(t).trim_end()
        };
        let parsed = t.parse::<f32>().ok().filter(|v| v.is_finite());
        let Some(v) = parsed else {
            if matches!(base_kind(&r.spec.kind), "number" | "slider") && r.spec.enabled {
                r.spec.error = "Enter a number".into();
            }
            return None;
        };
        r.spec.error.clear();
        self.set_num(id, v)
    }

    /// Forget a refused entry of one row (the keyboard was cancelled).
    pub fn clear_error(&mut self, id: &str) {
        if let Some(r) = self.rows.iter_mut().find(|r| r.spec.id == id) {
            r.spec.error.clear();
        }
    }

    /// Put one row back to its saved value.
    pub fn reset_row(&mut self, id: &str) -> Option<Change> {
        let r = self.find(id)?;
        r.cur = r.saved.clone();
        r.cleared = r.saved_cleared;
        r.spec.error.clear();
        if base_kind(&r.spec.kind) == "secret" {
            // nothing is pending (a secret is applied when typed) and a secret is never sent
            // back as a value: there is no change to report
            r.spec.secret_set = r.saved_set;
            return None;
        }
        Self::sync_spec(r);
        Some(Change {
            row: id.into(),
            value: self.value_of(id)?,
        })
    }

    /// The row's shown state (`flag`, `num`, `text`, `selected`, the checked choices) from its
    /// current value.
    fn sync_spec(r: &mut Row) {
        match r.cur.clone() {
            Val::Flag(b) => r.spec.flag = b,
            Val::Num(n) => {
                r.spec.num = n;
                r.spec.text = format_num(n, r.spec.step, &r.spec.unit);
            }
            Val::Text(t) => r.spec.text = t,
            Val::Sel(i) => {
                for (k, c) in r.spec.choices.iter_mut().enumerate() {
                    c.checked = k as i32 == i;
                }
                r.spec.selected = i;
                r.spec.text = r
                    .spec
                    .choices
                    .get(i as usize)
                    .map(|c| c.label.clone())
                    .unwrap_or_default();
            }
            Val::Multi(m) => {
                for (c, on) in r.spec.choices.iter_mut().zip(&m) {
                    c.checked = *on;
                }
                r.spec.text = multi_text(&r.spec.choices);
            }
            Val::Pairs(own) => r.spec.pairs = pair_rows(&r.spec.id, &own, &r.inh),
            Val::None => {}
        }
    }

    /// A rebuilt form takes over the edits of the form it replaces (6.2: the Lutris pages arrive
    /// when `schema` answers, a reload rebuilds; dirty rows stay with their page) and the current
    /// page by its id. When that page is gone it moves to the next page that is there and returns
    /// its label (the toast names it). A dirty row is carried only onto a row of the same kind.
    pub fn carry_from(&mut self, old: &FormState) -> Option<String> {
        for o in old.rows.iter().filter(|r| Self::row_dirty(r)) {
            if let Some(r) = self
                .rows
                .iter_mut()
                .find(|r| r.spec.id == o.spec.id && r.spec.kind == o.spec.kind)
            {
                if o.spec.kind == "secret" {
                    continue;
                }
                if let (Val::Pairs(was), Val::Pairs(edit), Val::Pairs(now)) =
                    (&o.saved, &o.cur, &r.saved)
                {
                    // the user's edits go onto what the file holds now: an entry Lutris added
                    // meanwhile stays (a whole-mapping Save would otherwise drop it)
                    r.cur = Val::Pairs(merge_pairs(was, edit, now));
                    r.cleared = o.cleared;
                    Self::sync_spec(r);
                    continue;
                }
                // a choice is carried by its id, not its index: a rebuilt list may have lost or
                // gained entries before it (an Undo that deleted a tag the Save created, a
                // status or an option renamed meanwhile; v2 defects-3)
                match (&o.cur, &r.cur) {
                    (Val::Multi(on), Val::Multi(_)) => {
                        let ticked: HashSet<&str> = o
                            .spec
                            .choices
                            .iter()
                            .zip(on)
                            .filter(|(_, on)| **on)
                            .map(|(c, _)| c.id.as_str())
                            .collect();
                        r.cur = Val::Multi(
                            r.spec
                                .choices
                                .iter()
                                .map(|c| ticked.contains(c.id.as_str()))
                                .collect(),
                        );
                    }
                    (Val::Sel(i), Val::Sel(_)) => {
                        let id = o.spec.choices.get(*i as usize).map(|c| c.id.as_str());
                        match id.and_then(|id| r.spec.choices.iter().position(|c| c.id == id)) {
                            Some(at) => r.cur = Val::Sel(at as i32),
                            // an Organize choice that is gone is not carried onto another one;
                            // a Lutris row's ids are its indexes, so the index stays
                            None if o.spec.id.starts_with("org.") => continue,
                            None => r.cur = o.cur.clone(),
                        }
                    }
                    _ => r.cur = o.cur.clone(),
                }
                r.cleared = o.cleared;
                Self::sync_spec(r);
            }
        }
        let was = old.page_id();
        if was.is_empty() || self.set_page_id(was) {
            return None;
        }
        // the next page of the old order that the new form has, else the last one
        let after = old.page_ids.iter().skip(old.page + 1);
        let to = after
            .filter_map(|id| self.page_ids.iter().position(|p| p == id))
            .next()
            .unwrap_or(self.pages.len().saturating_sub(1));
        self.page = to;
        self.pages.get(to).cloned()
    }

    /// Save on or off whatever the rows hold (a running game, a save on its way; 6.2).
    pub fn set_save_blocked(&mut self, on: bool) {
        self.save_blocked = on;
    }

    /// While a save is on its way the form is read-only (6.2, D83): every edit is refused and the
    /// rows are drawn greyed, so nothing can change between what was sent and what is marked
    /// saved.
    pub fn set_read_only(&mut self, on: bool) {
        self.read_only = on;
    }

    /// Is the form read-only now?
    pub fn read_only(&self) -> bool {
        self.read_only
    }

    /// What a save sends (D83): each named row's value and cleared state as they are now.
    pub fn sent(&self, ids: &[String]) -> Sent {
        Sent(
            self.rows
                .iter()
                .filter(|r| ids.contains(&r.spec.id))
                .map(|r| (r.spec.id.clone(), r.cur.clone(), r.cleared))
                .collect(),
        )
    }

    /// The writer wrote `sent` (6.2, D83): each of its rows' saved state is what was sent, so a
    /// row that changed after the send (it should not: the form is read-only meanwhile) stays
    /// dirty against what the file now holds.
    pub fn mark_written(&mut self, sent: &Sent) {
        for (id, v, cleared) in &sent.0 {
            if let Some(r) = self.rows.iter_mut().find(|r| r.spec.id == *id) {
                r.saved = v.clone();
                r.saved_cleared = *cleared;
            }
        }
    }

    /// A row differs from its saved state. A secret is dirty while a typed value is pending. A
    /// row cleared now and at the last save is clean whatever value it held meanwhile.
    fn row_dirty(r: &Row) -> bool {
        if r.cleared && r.saved_cleared {
            return false;
        }
        r.cur != r.saved || r.cleared != r.saved_cleared
    }

    /// What a save would write now: each dirty row's id and new value, secrets included (never
    /// shown; compared only). The app's window keeps this when it opens, and its Save writes only
    /// while it is still the same (spec 4.4, D34: what the user did not see is not saved).
    pub fn dirty_values(&self) -> Vec<(String, Val)> {
        self.rows
            .iter()
            .filter(|r| Self::row_dirty(r))
            .map(|r| (r.spec.id.clone(), r.cur.clone()))
            .collect()
    }

    /// The rows that differ from their saved state: (row id, kind, label, saved text, new text).
    /// A secret row's texts are never given out (both are empty); the caller masks it.
    pub fn pending(&self) -> Vec<(String, String, String, String, String)> {
        let text = |v: &Val| match v {
            Val::Text(t) => t.clone(),
            Val::Flag(b) => b.to_string(),
            Val::Num(n) => n.to_string(),
            Val::Sel(i) => i.to_string(),
            Val::Multi(m) => format!("{m:?}"),
            // NAME=value per entry, a secret-looking name's value masked (D40) and an empty one
            // "not set"; the separator starts with a space, so the mask of free text (which takes
            // a value up to the next space) never takes it into a value (v2 defects-2)
            Val::Pairs(own) => own
                .iter()
                .map(|(k, v)| {
                    if lco_core::mask::is_secret_name(k) {
                        if v.is_empty() {
                            format!("{k} (not set)")
                        } else {
                            format!("{k}={}", lco_core::mask::MASK)
                        }
                    } else {
                        format!("{k}={v}")
                    }
                })
                .collect::<Vec<_>>()
                .join(" ; "),
            Val::None => String::new(),
        };
        self.rows
            .iter()
            .filter(|r| Self::row_dirty(r))
            .map(|r| {
                let secret = base_kind(&r.spec.kind) == "secret";
                (
                    r.spec.id.clone(),
                    r.spec.kind.clone(),
                    r.spec.label.clone(),
                    if secret {
                        String::new()
                    } else {
                        text(&r.saved)
                    },
                    if secret { String::new() } else { text(&r.cur) },
                )
            })
            .collect()
    }

    /// Tests: a row whose value changed and is not saved yet (what an edit that waits for Save
    /// leaves behind; a form with no Save button applies each change at once).
    #[cfg(any(test, feature = "test-support"))]
    pub fn set_pending_text(&mut self, id: &str, value: &str) {
        if let Some(r) = self.find(id) {
            r.cur = Val::Text(value.into());
            r.spec.text = value.into();
        }
    }

    /// Is any row different from the saved state?
    pub fn dirty(&self) -> bool {
        self.rows.iter().any(Self::row_dirty)
    }

    /// Number of visible rows with an error (a hidden row cannot be fixed, so it does not block).
    pub fn errors(&self) -> usize {
        self.rows
            .iter()
            .filter(|r| !r.spec.error.is_empty() && self.is_visible(r))
            .count()
    }

    /// Mark everything saved (after the owner wrote it); returns every changed row.
    /// A form with an error saves nothing (the Save button is disabled, and a theme that calls
    /// `save` anyway must not commit an invalid value).
    pub fn save(&mut self) -> Vec<Change> {
        if self.errors() > 0 {
            let n = self.errors();
            self.refused = Some(if n == 1 {
                "Not saved: one row has a problem".into()
            } else {
                format!("Not saved: {n} rows have a problem")
            });
            return Vec::new();
        }
        self.refused = None;
        let mut out = Vec::new();
        for r in &mut self.rows {
            if Self::row_dirty(r) {
                out.push(Change {
                    row: r.spec.id.clone(),
                    value: r.cur.clone(),
                });
                if base_kind(&r.spec.kind) == "secret" {
                    // the owner has the secret now; the row forgets it
                    r.saved_set = true;
                    r.saved = Val::Text(String::new());
                    r.cur = r.saved.clone();
                } else {
                    r.saved = r.cur.clone();
                }
                r.saved_cleared = r.cleared;
            }
        }
        out
    }

    /// The reason the last `save()` saved nothing, once.
    pub fn take_refusal(&mut self) -> Option<String> {
        self.refused.take()
    }

    /// Put every row back (and clear every row error); returns the reverted rows.
    pub fn revert(&mut self) -> Vec<Change> {
        let ids: Vec<String> = self
            .rows
            .iter()
            .filter(|r| Self::row_dirty(r) || !r.spec.error.is_empty())
            .map(|r| r.spec.id.clone())
            .collect();
        ids.iter().filter_map(|id| self.reset_row(id)).collect()
    }

    /// The words of a row (`shown`, `note`, `has-value`, `side-text`, `can-reset`, `opens`; 1.21), worded like every host does.
    fn row_words(f: &mut FormRow, organize: bool) {
        use lco_core::ui_words as w;
        let facts = w::RowFacts {
            kind: &f.kind,
            label: &f.label,
            help: &f.help,
            text: &f.text,
            unit: &f.unit,
            num: f64::from(f.num),
            flag: f.flag,
            unset: f.unset,
            secret_set: f.secret_set,
            choice_label: usize::try_from(f.selected)
                .ok()
                .and_then(|i| f.choices.get(i))
                .map(|c| c.label.as_str()),
            pairs: f.pairs.len(),
            badge: &f.badge,
            inherited: f.inherited,
            inherited_from: &f.inherited_from,
            enabled: f.enabled,
            choices: f.choices.len(),
        };
        let (shown, note, side) = (
            w::row_shown(&facts),
            w::row_note(&facts),
            w::row_side_text(&facts),
        );
        let (can_reset, has_value) = (w::row_can_reset(&facts), w::row_has_value(&facts));
        let opens = w::row_opens(&f.kind, f.choices.len(), organize).to_string();
        f.shown = shown;
        f.note = note;
        f.side_text = side;
        f.can_reset = can_reset;
        f.has_value = has_value;
        f.opens = opens;
        f.head_text = w::form_head_text(&f.kind, &f.label, &f.shown);
    }

    /// The `Form` for `Forms.current`: only the current page, only visible rows.
    pub fn to_form(&self) -> Form {
        let organize = self
            .page_ids
            .get(self.page)
            .is_some_and(|p| p == "organize");
        let rows: Vec<FormRow> = self
            .rows
            .iter()
            .filter(|r| r.page == self.page && self.is_visible(r))
            .map(|r| {
                let mut f = FormRow {
                    dirty: Self::row_dirty(r),
                    ..r.spec.clone()
                };
                if self.read_only && !matches!(f.kind.as_str(), "info" | "section") {
                    f.enabled = false;
                }
                if r.cleared && r.org {
                    // unknown: an em dash and no control position (R1-3)
                    f.unset = true;
                } else if r.cleared {
                    // the game file does not hold it: the inherited value, dimmed (6.2)
                    f.inherited = true;
                    f.text = r.spec.default_text.clone();
                }
                Self::row_words(&mut f, organize);
                f
            })
            .collect();
        let errors = self.errors() as i32;
        let dirty = self.dirty();
        // a dot on every page that holds a dirty row (6.2)
        let page_icons: Vec<String> = if self.page_ids.is_empty() {
            Vec::new()
        } else {
            (0..self.pages.len())
                .map(|p| {
                    if self.rows.iter().any(|r| r.page == p && Self::row_dirty(r)) {
                        "dirty".to_string()
                    } else {
                        String::new()
                    }
                })
                .collect()
        };
        let n = self.dirty_count();
        let save_label = match (self.page_ids.is_empty(), n) {
            (true, _) => String::new(),
            (false, 0) => "Save".into(),
            (false, 1) => "Save (1 change)".into(),
            (false, n) => format!("Save ({n} changes)"),
        };
        let brief = lco_core::ui_words::form_brief(rows.first().map(|r| r.default_text.as_str()));
        let (setting_count, button_count) =
            lco_core::ui_words::form_counts(rows.iter().map(|r| r.kind.as_str()));
        let style = lco_core::ui_words::form_style(
            &self.id,
            self.page_ids.first().map(String::as_str).unwrap_or(""),
        );
        let nested = lco_core::ui_words::form_nested(
            &self.id,
            page_icons.first().map(String::as_str).unwrap_or(""),
        );
        Form {
            id: self.id.clone(),
            title: self.title.clone(),
            subtitle: self.subtitle.clone(),
            pages: self.pages.clone(),
            page: self.page as i32,
            rows,
            dirty,
            can_save: dirty && errors == 0 && !self.save_blocked,
            can_revert: dirty && !self.read_only,
            errors,
            footer: self.footer.clone(),
            page_ids: self.page_ids.clone(),
            page_icons,
            save_label,
            brief,
            // the sign before each page of Settings (1.21); no other form has any
            page_glyphs: if self.id == "settings" {
                self.page_ids
                    .iter()
                    .map(|p| lco_core::sign::page_glyph(p).to_string())
                    .collect()
            } else {
                Vec::new()
            },
            note: String::new(),
            ring: Vec::new(),
            style: style.to_string(),
            direct: false,
            nested,
            setting_count,
            button_count,
            up: String::new(),
            // the Hub keeps no drill-down level (Forms.press answers -1): 1.21 defaults
            level: String::new(),
            sub_row: -1,
            own_back: false,
            pad_model: String::new(),
        }
    }

    /// The id of the form.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The kind of a row as the form edits it (for `Forms.activate`: text rows open the keyboard);
    /// a 1.2 kind is reported as the kind it edits like (`rating` as `number`, 6.2).
    pub fn kind_of(&self, id: &str) -> Option<&str> {
        self.rows
            .iter()
            .find(|r| r.spec.id == id)
            .map(|r| base_kind(&r.spec.kind))
    }

    /// The id of the page a row is on ("" for a form without page ids).
    pub fn page_id_of(&self, id: &str) -> Option<&str> {
        let r = self.rows.iter().find(|r| r.spec.id == id)?;
        Some(self.page_ids.get(r.page).map(String::as_str).unwrap_or(""))
    }

    /// Change the label of a row (a count that arrived later); false when there is no such row.
    pub fn set_label(&mut self, id: &str, label: &str) -> bool {
        match self.rows.iter_mut().find(|r| r.spec.id == id) {
            Some(r) => {
                r.spec.label = label.to_string();
                true
            }
            None => false,
        }
    }

    /// The label of a row.
    pub fn label_of(&self, id: &str) -> Option<String> {
        self.rows
            .iter()
            .find(|r| r.spec.id == id)
            .map(|r| r.spec.label.clone())
    }

    /// The choices of a choice or multichoice row as the form shows them now, and whether the
    /// row is unset (its `checked` marks mean nothing then; 6.2, R1-3).
    pub fn choices(&self, id: &str) -> Option<(Vec<Choice>, bool)> {
        let r = self.rows.iter().find(|r| r.spec.id == id)?;
        Some((r.spec.choices.clone(), r.cleared))
    }

    /// A form-owned picker returns its set to a multichoice row (6.0 `picker-multi` Done): the
    /// row holds exactly `on` (one mark per choice). None when nothing changed, the lengths
    /// differ or the form is read-only.
    pub fn set_multi(&mut self, id: &str, on: &[bool]) -> Option<Change> {
        let r = self.find(id)?;
        if base_kind(&r.spec.kind) != "multichoice"
            || !r.spec.enabled
            || on.len() != r.spec.choices.len()
        {
            return None;
        }
        let v = Val::Multi(on.to_vec());
        if r.cur == v && !r.cleared {
            return None;
        }
        r.cur = v;
        r.cleared = false;
        Self::sync_spec(r);
        Some(Change {
            row: id.into(),
            value: r.cur.clone(),
        })
    }

    /// A choice the form adds to a multichoice row (a tag typed in the form's picker, pending
    /// until Save, 6.2): it is not in the saved value, so a checked one makes the row dirty.
    pub fn add_choice(&mut self, id: &str, c: Choice) -> Option<Change> {
        let r = self.find(id)?;
        if base_kind(&r.spec.kind) == "choice" && r.spec.enabled {
            // a one-of row: listed only (the indexes of the old choices stay); `choose` picks it
            r.spec.choices.push(c);
            return Some(Change {
                row: id.into(),
                value: r.cur.clone(),
            });
        }
        if base_kind(&r.spec.kind) != "multichoice" || !r.spec.enabled {
            return None;
        }
        let on = c.checked;
        r.spec.choices.push(c);
        if let Val::Multi(m) = &mut r.saved {
            m.push(false);
        }
        if let Val::Multi(m) = &mut r.cur {
            m.push(on);
        }
        if on {
            r.cleared = false;
        }
        Self::sync_spec(r);
        Some(Change {
            row: id.into(),
            value: r.cur.clone(),
        })
    }

    /// The choice ids of a choice row and the selected index.
    #[cfg(any(test, feature = "test-support"))]
    pub fn row_choices(&self, id: &str) -> Option<(Vec<String>, i32)> {
        let r = self.rows.iter().find(|r| r.spec.id == id)?;
        Some((
            r.spec.choices.iter().map(|c| c.id.to_string()).collect(),
            r.spec.selected,
        ))
    }

    /// What `Forms.activate(id)` should open the keyboard with, for text-like rows.
    pub fn text_target(&self, id: &str) -> Option<super::textentry::OpenSpec> {
        if self.read_only {
            return None;
        }
        let r = self.rows.iter().find(|r| r.spec.id == id)?;
        if !matches!(
            base_kind(&r.spec.kind),
            "text" | "path" | "color" | "secret" | "number"
        ) || !r.spec.enabled
        {
            return None;
        }
        let layout = if r.date {
            super::textentry::Layout::Date
        } else {
            super::textentry::Layout::for_row_kind(base_kind(&r.spec.kind))
        };
        Some(super::textentry::OpenSpec {
            owner: format!("form:{id}"),
            title: r.spec.label.clone(),
            value: match base_kind(&r.spec.kind) {
                "secret" => String::new(),
                // the keyboard takes the bare number; the unit is only for display
                "number" => format_num(r.spec.num, r.spec.step, ""),
                _ => r.spec.text.clone(),
            },
            placeholder: r.spec.placeholder.clone(),
            layout,
            secret: base_kind(&r.spec.kind) == "secret",
            max_length: 0,
            length_unit: Default::default(),
            multiline: r.spec.kind == "longtext",
            hint: String::new(),
        })
    }
}

/// The kind a 1.2 row kind is edited as (7.1: `rating` steps like `number`, `status` picks like
/// `choice`, `tags` like `multichoice`, `longtext` is text that keeps its lines); every other
/// kind is itself.
pub fn base_kind(kind: &str) -> &str {
    match kind {
        "rating" => "number",
        "status" => "choice",
        "tags" => "multichoice",
        "longtext" => "text",
        k => k,
    }
}

/// The user's edits of a pairs row (`was` to `edit`) applied to `now`, what the file holds after
/// a reload: changed and added entries set, removed ones gone, every other entry of `now` kept.
fn merge_pairs(
    was: &[(String, String)],
    edit: &[(String, String)],
    now: &[(String, String)],
) -> Vec<(String, String)> {
    let mut out = now.to_vec();
    for (k, _) in was
        .iter()
        .filter(|(k, _)| !edit.iter().any(|(e, _)| e == k))
    {
        out.retain(|(o, _)| o != k);
    }
    for (k, v) in edit
        .iter()
        .filter(|(k, v)| !was.iter().any(|(w, wv)| w == k && wv == v))
    {
        match out.iter_mut().find(|(o, _)| o == k) {
            Some(e) => e.1 = v.clone(),
            None => out.push((k.clone(), v.clone())),
        }
    }
    out
}

/// The `Pair`s of a `pairs` row: the game's own entries in order, then the inherited ones it does
/// not override. A secret-looking name's value is never put in a `Pair` (`secret-set` says
/// whether one is set; D40).
fn pair_rows(row: &str, own: &[(String, String)], inh: &[(String, String, String)]) -> Vec<Pair> {
    let pair = |k: &str, v: &str, inherited: bool, source: &str| {
        let secret = lco_core::mask::is_secret_name(k);
        Pair {
            id: format!("{row}/{k}"),
            key: k.to_string(),
            value: if secret { String::new() } else { v.to_string() },
            secret,
            secret_set: secret && !v.is_empty(),
            error: String::new(),
            inherited,
            source: source.to_string(),
            shown: lco_core::ui_words::pair_shown(secret, v),
            note: lco_core::ui_words::pair_note(inherited, source),
            line: String::new(),
        }
    };
    let mut out: Vec<Pair> = own.iter().map(|(k, v)| pair(k, v, false, "")).collect();
    out.extend(
        inh.iter()
            .filter(|(k, ..)| !own.iter().any(|(o, _)| o == k))
            .map(|(k, v, s)| pair(k, v, true, s)),
    );
    for p in &mut out {
        p.line = lco_core::ui_words::pair_line(&p.key, &p.shown, p.inherited, &p.note);
    }
    out
}

fn multi_text(cs: &[Choice]) -> String {
    let on: Vec<&str> = cs
        .iter()
        .filter(|c| c.checked)
        .map(|c| c.label.as_str())
        .collect();
    match on.len() {
        0 => "None".into(),
        1..=2 => on.join(", "),
        n => format!("{n} selected"),
    }
}

/// Sane bounds for a number row: both finite, `min <= max`. A manifest that gives only a `min`
/// above the default `max` would otherwise panic `f32::clamp`; the maximum is raised to the
/// minimum.
pub fn bounds(min: f32, max: f32) -> (f32, f32) {
    let min = if min.is_finite() { min } else { 0.0 };
    let max = if max.is_finite() { max } else { min };
    (min, max.max(min))
}

#[cfg(test)]
#[path = "forms_tests.rs"]
mod tests;
