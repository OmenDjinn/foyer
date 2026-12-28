//! The generic text-entry target behind the on-screen keyboard and the physical keyboard (finding
//! K4). One model serves search, form rows (text, secret, path, colour), renaming and extension
//! prompts; `owner` says which. It has an alpha page, a **symbols page** that covers every ASCII
//! punctuation mark (launch options need `- = % / " $ { } : ; \ | ~`), and a numeric page.
//!
//! Pure logic, no Slint. The cursor counts characters, not bytes.

use super::mirror::{OskKey, OskRow};
use unicode_segmentation::UnicodeSegmentation;

/// Key set and validation rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Layout {
    /// Any text.
    #[default]
    Text,
    /// Any text with `@` and `.` on the first page.
    #[allow(dead_code)] // contract value in api.slint
    Email,
    /// Digits, one dot, a leading minus.
    Number,
    /// Any text with `/ : .` on the first page.
    #[allow(dead_code)] // contract value in api.slint
    Url,
    /// Any text with `/ ~ . - _` on the first page.
    Path,
    /// `#` and hex digits, 6 or 8 of them.
    Hex,
    /// Any text, masked.
    Password,
    /// A date: digits and `-` (`YYYY-MM-DD`, `YYYY-MM` or `YYYY`, phase 4 6.10); the digit page.
    Date,
}

impl Layout {
    /// Parse the `TextEntry.layout` string; unknown values are `Text`.
    #[cfg(any(test, feature = "test-support"))]
    pub fn parse(s: &str) -> Layout {
        match s {
            "email" => Layout::Email,
            "number" => Layout::Number,
            "url" => Layout::Url,
            "path" => Layout::Path,
            "hex" => Layout::Hex,
            "password" => Layout::Password,
            "date" => Layout::Date,
            _ => Layout::Text,
        }
    }
    /// The string a theme sees.
    pub fn as_str(self) -> &'static str {
        match self {
            Layout::Text => "text",
            Layout::Email => "email",
            Layout::Number => "number",
            Layout::Url => "url",
            Layout::Path => "path",
            Layout::Hex => "hex",
            Layout::Password => "password",
            Layout::Date => "date",
        }
    }
    /// The layout a form row kind uses.
    pub fn for_row_kind(kind: &str) -> Layout {
        match kind {
            "secret" => Layout::Password,
            "path" => Layout::Path,
            "color" => Layout::Hex,
            "number" => Layout::Number,
            _ => Layout::Text,
        }
    }
}

/// Key page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Page {
    /// Letters.
    #[default]
    Alpha,
    /// Punctuation.
    Symbols,
    /// Digits (the number and hex layouts live here).
    Numeric,
}

impl Page {
    /// The string a theme sees.
    pub fn as_str(self) -> &'static str {
        match self {
            Page::Alpha => "alpha",
            Page::Symbols => "symbols",
            Page::Numeric => "numeric",
        }
    }
}

/// What a key press did, for the caller (Hub).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Nothing visible changed.
    None,
    /// The value changed (live search follows this).
    Edited,
    /// Accepted: write `value` to whatever `owner` names.
    Committed {
        /// The target.
        owner: String,
        /// The text.
        value: String,
    },
    /// Cancelled: leave the target unchanged.
    Cancelled {
        /// The target.
        owner: String,
    },
}

/// What to open the keyboard for.
#[derive(Debug, Clone, Default)]
pub struct OpenSpec {
    /// Target id: `search`, `form:<row-id>`, `rename:<id>`, `prompt:<id>`.
    pub owner: String,
    /// Heading.
    pub title: String,
    /// Initial text (ignored for secrets: a stored secret is never shown or edited in place).
    pub value: String,
    /// Greyed hint when empty.
    pub placeholder: String,
    /// Key set.
    pub layout: Layout,
    /// Mask the text.
    pub secret: bool,
    /// 0 = unlimited.
    pub max_length: usize,
    /// What `max_length` counts (the owner's unit).
    pub length_unit: LengthUnit,
    /// 1.2: Return inserts a newline and only Done commits (6.0; a custom field's options, 6.12).
    pub multiline: bool,
    /// 1.2: a line under the entry ("One option per line", "0 means no limit").
    pub hint: String,
}

/// The unit a maximum length is counted in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LengthUnit {
    /// Unicode scalar values.
    #[default]
    Chars,
    /// Grapheme clusters, what a person sees as one letter.
    #[allow(dead_code)] // contract value in api.slint
    Graphemes,
    /// UTF-8 bytes (a field stored in a fixed buffer).
    #[allow(dead_code)] // contract value in api.slint
    Bytes,
}

fn measure(unit: LengthUnit, chars: &[char]) -> usize {
    match unit {
        LengthUnit::Chars => chars.len(),
        LengthUnit::Bytes => chars.iter().map(|c| c.len_utf8()).sum(),
        LengthUnit::Graphemes => {
            let s: String = chars.iter().collect();
            s.graphemes(true).count()
        }
    }
}

/// Char offsets where a grapheme cluster starts, plus the end.
fn cluster_bounds(chars: &[char]) -> Vec<usize> {
    let s: String = chars.iter().collect();
    let mut out = Vec::new();
    let mut n = 0;
    for g in s.graphemes(true) {
        out.push(n);
        n += g.chars().count();
    }
    out.push(n);
    out
}

/// The text-entry state.
#[derive(Debug, Clone, Default)]
pub struct TextEntry {
    active: bool,
    owner: String,
    title: String,
    chars: Vec<char>,
    placeholder: String,
    layout: Layout,
    secret: bool,
    cursor: usize,
    max_length: usize,
    /// the last insert was cut by `max_length` (its error is set once the insert is done)
    cut: bool,
    length_unit: LengthUnit,
    shift: bool,
    caps: bool,
    page: Page,
    error: String,
    multiline: bool,
    hint: String,
    suggestions: Vec<super::mirror::Choice>,
    /// The Today key's date (`YYYY-MM-DD`); `None` reads the local clock. Tests set it.
    today: Option<String>,
}

/// The line of a date entry that is not `YYYY`, `YYYY-MM` or `YYYY-MM-DD` (6.0 Text entry).
pub const DATE_ERROR: &str = "Use YYYY, YYYY-MM or YYYY-MM-DD";

/// The local date as `YYYY-MM-DD` (the Today key of the date layout, 6.0). Empty when the clock
/// cannot be read.
pub fn local_today() -> String {
    // SAFETY: `time` takes a null pointer; `localtime_r` writes only into the zeroed `tm` we own.
    let tm = unsafe {
        let t = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&t, &mut tm).is_null() {
            return String::new();
        }
        tm
    };
    format!(
        "{:04}-{:02}-{:02}",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday
    )
}

const PUNCT_1: &str = "!@#$%^&*()";
const PUNCT_2: &str = "-_=+[]{}\\|";
const PUNCT_3: &str = ";:'\",.<>/?~`";

fn key(label: &str, action: &str, wide: i32, kind: &str) -> OskKey {
    OskKey {
        label: label.into(),
        action: action.into(),
        wide,
        kind: kind.into(),
        enabled: true,
        active: false,
    }
}

fn ch(c: char) -> OskKey {
    key(&c.to_string(), &format!("char:{c}"), 1, "char")
}

fn row(keys: Vec<OskKey>) -> OskRow {
    OskRow { keys }
}

impl TextEntry {
    /// A closed model.
    pub fn new() -> TextEntry {
        TextEntry::default()
    }

    /// Open the keyboard for a target. The first page is numeric for number and hex layouts.
    pub fn open(&mut self, spec: OpenSpec) {
        let secret = spec.secret || spec.layout == Layout::Password;
        let mut chars: Vec<char> = if secret {
            Vec::new()
        } else {
            sanitize(&spec.value, spec.layout)
        };
        if spec.max_length > 0 {
            // cut on a cluster boundary: whole clusters only
            let bounds = cluster_bounds(&chars);
            let keep = bounds
                .iter()
                .rev()
                .copied()
                .find(|&b| measure(spec.length_unit, &chars[..b]) <= spec.max_length)
                .unwrap_or(0);
            chars.truncate(keep);
        }
        self.active = true;
        self.owner = spec.owner;
        self.title = spec.title;
        self.cursor = chars.len();
        self.chars = chars;
        self.placeholder = spec.placeholder;
        self.layout = spec.layout;
        self.secret = secret;
        self.max_length = spec.max_length;
        self.length_unit = spec.length_unit;
        self.shift = false;
        self.caps = false;
        self.error.clear();
        self.multiline = spec.multiline;
        self.hint = spec.hint;
        self.suggestions.clear();
        if spec.multiline && !secret {
            // the lines keep their newlines (sanitize drops control characters)
            let mut out: Vec<char> = Vec::new();
            for (i, line) in spec.value.split('\n').enumerate() {
                if i > 0 {
                    out.push('\n');
                }
                out.extend(sanitize(line, spec.layout));
            }
            self.cursor = out.len();
            self.chars = out;
        }
        self.page = if matches!(spec.layout, Layout::Number | Layout::Hex | Layout::Date) {
            Page::Numeric
        } else {
            Page::Alpha
        };
    }

    /// Show another key page first (6.2: the launch options open on the symbols page, where
    /// `-`, `=`, `"` and `/` are; ledger r12-HW-11).
    pub fn start_on(&mut self, page: Page) {
        if self.active {
            self.page = page;
        }
    }

    /// 1.2: Return inserts a newline (`TextEntry.multiline`).
    pub fn multiline(&self) -> bool {
        self.multiline
    }

    /// 1.2: the line under the entry (`TextEntry.hint`).
    pub fn hint(&self) -> &str {
        &self.hint
    }

    /// 1.2: the live suggestions (`TextEntry.suggestions`), set by the owner after each edit.
    pub fn suggestions(&self) -> &[super::mirror::Choice] {
        &self.suggestions
    }

    /// Set the suggestions of the current text.
    pub fn set_suggestions(&mut self, s: Vec<super::mirror::Choice>) {
        self.suggestions = s;
    }

    /// Put a whole text in place (a picked suggestion): the cursor at the end, the error cleared.
    pub fn set_value(&mut self, v: &str) -> Outcome {
        if !self.active {
            return Outcome::None;
        }
        self.chars = sanitize(v, self.layout);
        self.cursor = self.chars.len();
        self.error.clear();
        Outcome::Edited
    }

    /// Is the keyboard open?
    pub fn active(&self) -> bool {
        self.active
    }
    /// The target.
    pub fn owner(&self) -> &str {
        &self.owner
    }
    /// The real text (for the owner; a theme gets [`TextEntry::display_value`]).
    pub fn value(&self) -> String {
        self.chars.iter().collect()
    }
    /// What `TextEntry.value` holds: the text, or bullets for a secret (the real text never
    /// reaches a theme).
    pub fn display_value(&self) -> String {
        if self.secret {
            "\u{2022}".repeat(self.chars.len())
        } else {
            self.value()
        }
    }
    /// What `TextEntry.before-cursor` holds: the first `cursor` characters of
    /// [`TextEntry::display_value`].
    pub fn display_before_cursor(&self) -> String {
        if self.secret {
            "\u{2022}".repeat(self.cursor)
        } else {
            self.chars[..self.cursor].iter().collect()
        }
    }
    /// Cursor position in characters.
    pub fn cursor(&self) -> usize {
        self.cursor
    }
    /// Layout.
    pub fn layout(&self) -> Layout {
        self.layout
    }
    /// Is the text masked?
    pub fn secret(&self) -> bool {
        self.secret
    }
    /// Heading.
    pub fn title(&self) -> &str {
        &self.title
    }
    /// Placeholder.
    pub fn placeholder(&self) -> &str {
        &self.placeholder
    }
    /// Current page.
    pub fn page(&self) -> Page {
        self.page
    }
    /// One-shot shift is on.
    pub fn shift(&self) -> bool {
        self.shift
    }
    /// Caps lock is on.
    pub fn caps(&self) -> bool {
        self.caps
    }
    /// Validation message, empty when fine.
    pub fn error(&self) -> &str {
        &self.error
    }

    /// Set the error line of the open entry (an owner's live check, e.g. the D19 name rules of
    /// spec 6.3); "" clears it.
    pub fn set_error(&mut self, e: &str) {
        self.error = e.to_string();
    }
    /// The last insert lost characters to `max_length`: its error is [`TextEntry::limit_text`]
    /// (an owner's live check that finds nothing else wrong keeps it).
    pub fn limit_refused(&self) -> bool {
        self.max_length > 0 && self.error == self.limit_text()
    }
    /// Maximum length, 0 for none.
    pub fn max_length(&self) -> usize {
        self.max_length
    }

    fn upper(&self) -> bool {
        self.shift || self.caps
    }

    fn insert(&mut self, s: &str) -> bool {
        let mut changed = false;
        if self.layout == Layout::Number {
            // a number refuses text with anything else in it, whole, and says so (it used to
            // drop the odd characters: "1e9" became 19). A decimal comma counts as a point.
            let t: String = s.chars().map(|c| if c == ',' { '.' } else { c }).collect();
            let mut probe = self.chars.clone();
            let mut at = self.cursor;
            let ok = t.chars().all(|c| {
                let a = accepts(Layout::Number, c, &probe, at, true);
                if a {
                    probe.insert(at, c);
                    at += 1;
                }
                a
            });
            if !ok && !t.is_empty() {
                self.error = "Enter a number".into();
                return false;
            }
            return self.insert_checked(&t);
        }
        let start = self.cursor;
        for c in s.chars() {
            if !accepts(self.layout, c, &self.chars, self.cursor, true) {
                continue;
            }
            self.chars.insert(self.cursor, c);
            self.cursor += 1;
            changed = true;
        }
        let changed = changed && self.fit_inserted(start);
        self.finish_insert(changed)
    }

    /// After an insert from `start` to the cursor: if the text is over the limit, take back whole
    /// grapheme clusters from the end of what was inserted (never half of a flag, a ZWJ sequence
    /// or a Hangul syllable). False when nothing of it fits.
    fn fit_inserted(&mut self, start: usize) -> bool {
        if self.max_length > 0 {
            while measure(self.length_unit, &self.chars) > self.max_length && self.cursor > start {
                self.cut = true;
                let prev = cluster_bounds(&self.chars)
                    .into_iter()
                    .rfind(|&b| b < self.cursor)
                    .unwrap_or(start)
                    .max(start);
                self.chars.drain(prev..self.cursor);
                self.cursor = prev;
            }
        }
        self.cursor > start
    }

    /// Insert text already checked by the layout rules (length limit still applies).
    fn insert_checked(&mut self, s: &str) -> bool {
        let start = self.cursor;
        for c in s.chars() {
            self.chars.insert(self.cursor, c);
            self.cursor += 1;
        }
        let changed = self.cursor > start && self.fit_inserted(start);
        self.finish_insert(changed)
    }

    /// After an insert: the cursor sits on a grapheme boundary (a regional indicator typed
    /// before a lone one forms a flag, a combining accent joins the letter before it), and a
    /// change clears the error.
    fn finish_insert(&mut self, changed: bool) -> bool {
        if changed {
            let b = cluster_bounds(&self.chars);
            if let Some(&edge) = b.iter().find(|&&x| x >= self.cursor) {
                self.cursor = edge;
            }
            self.error.clear();
        }
        // a character the limit refused says why (6.3: the 61st character of a name)
        if std::mem::take(&mut self.cut) {
            self.error = self.limit_text();
        }
        changed
    }

    /// The error of a refused character: "60 characters at most" (6.3), in the limit's unit.
    pub fn limit_text(&self) -> String {
        let unit = match self.length_unit {
            LengthUnit::Bytes => "bytes",
            LengthUnit::Chars | LengthUnit::Graphemes => "characters",
        };
        format!("{} {unit} at most", self.max_length)
    }

    /// Text from a physical keyboard or a paste. Control characters and characters the layout
    /// does not allow are dropped; the rest is inserted at the cursor.
    pub fn type_text(&mut self, s: &str) -> Outcome {
        if !self.active {
            return Outcome::None;
        }
        let o = if self.insert(s) {
            Outcome::Edited
        } else {
            Outcome::None
        };
        self.date_live(o)
    }

    /// Move the cursor by `delta` grapheme clusters, clamped. The cursor is a character index;
    /// it always lands on a cluster boundary.
    pub fn move_cursor(&mut self, delta: i32) {
        let b = cluster_bounds(&self.chars);
        // the boundary at or before the cursor
        let at = b.iter().rposition(|&x| x <= self.cursor).unwrap_or(0) as i64;
        let on_edge = b[at as usize] == self.cursor;
        let mut i = at;
        if delta < 0 && !on_edge {
            i += 1; // mid-cluster: the first step left reaches the cluster start
        }
        i = (i + i64::from(delta)).clamp(0, b.len() as i64 - 1);
        self.cursor = b[i as usize];
    }

    /// Empty the text.
    pub fn clear(&mut self) -> Outcome {
        if self.chars.is_empty() {
            return Outcome::None;
        }
        self.chars.clear();
        self.cursor = 0;
        self.error.clear();
        Outcome::Edited
    }

    /// Delete before the cursor.
    pub fn backspace(&mut self) -> Outcome {
        if self.cursor == 0 {
            return Outcome::None;
        }
        let b = cluster_bounds(&self.chars);
        let start = b
            .iter()
            .rev()
            .find(|&&x| x < self.cursor)
            .copied()
            .unwrap_or(0);
        self.chars.drain(start..self.cursor);
        self.cursor = start;
        self.error.clear();
        Outcome::Edited
    }

    /// Delete the character after the cursor (the Delete key of a keyboard).
    pub fn delete_forward(&mut self) -> Outcome {
        let b = cluster_bounds(&self.chars);
        let Some(&end) = b.iter().find(|&&x| x > self.cursor) else {
            return Outcome::None;
        };
        self.chars.drain(self.cursor..end);
        self.error.clear();
        Outcome::Edited
    }

    /// Accept. Hex and number layouts validate first; a bad value stays open with an error.
    pub fn commit(&mut self) -> Outcome {
        if !self.active {
            return Outcome::None;
        }
        let value = self.value();
        if let Some(e) = validate(self.layout, &value) {
            self.error = e;
            return Outcome::None;
        }
        self.active = false;
        let owner = std::mem::take(&mut self.owner);
        self.chars.clear();
        self.cursor = 0;
        Outcome::Committed { owner, value }
    }

    /// Cancel.
    pub fn cancel(&mut self) -> Outcome {
        if !self.active {
            return Outcome::None;
        }
        self.active = false;
        self.chars.clear();
        self.cursor = 0;
        Outcome::Cancelled {
            owner: std::mem::take(&mut self.owner),
        }
    }

    /// A key of the on-screen keyboard, by its action string.
    pub fn press(&mut self, action: &str) -> Outcome {
        let o = self.press_key(action);
        self.date_live(o)
    }

    /// Set the Today key's date (tests; the app reads the local clock).
    #[cfg(any(test, feature = "test-support"))]
    pub fn set_today(&mut self, date: &str) {
        self.today = Some(date.to_string());
    }

    /// The live check of a date entry (6.0): after an edit the error says when the text is not
    /// `YYYY`, `YYYY-MM` or `YYYY-MM-DD` (empty text is no error: the owner decides).
    fn date_live(&mut self, o: Outcome) -> Outcome {
        if self.layout == Layout::Date
            && o == Outcome::Edited
            && self.error.is_empty()
            && let Some(e) = validate(Layout::Date, &self.value())
        {
            self.error = e;
        }
        o
    }

    fn press_key(&mut self, action: &str) -> Outcome {
        if !self.active {
            return Outcome::None;
        }
        if let Some(rest) = action.strip_prefix("char:") {
            let out = if self.insert(rest) {
                Outcome::Edited
            } else {
                Outcome::None
            };
            if self.shift && out == Outcome::Edited {
                self.shift = false;
            }
            return out;
        }
        match action {
            "shift" => {
                // off -> shift (one letter) -> caps -> off
                if self.caps {
                    self.caps = false;
                    self.shift = false;
                } else if self.shift {
                    self.shift = false;
                    self.caps = true;
                } else {
                    self.shift = true;
                }
                Outcome::None
            }
            "backspace" => self.backspace(),
            "delete" => self.delete_forward(),
            "space" => {
                let o = if self.insert(" ") {
                    Outcome::Edited
                } else {
                    Outcome::None
                };
                self.shift = false;
                o
            }
            "clear" => self.clear(),
            "enter" if self.multiline => {
                // Return in a multiline entry is a newline; Done (Menu) commits (6.0)
                if self.max_length > 0
                    && measure(self.length_unit, &self.chars) + 1 > self.max_length
                {
                    return Outcome::None;
                }
                self.chars.insert(self.cursor, '\n');
                self.cursor += 1;
                self.error.clear();
                Outcome::Edited
            }
            "done" | "enter" => self.commit(),
            "symbols" => {
                self.page = Page::Symbols;
                Outcome::None
            }
            "alpha" => {
                self.page = Page::Alpha;
                Outcome::None
            }
            "numeric" => {
                self.page = Page::Numeric;
                Outcome::None
            }
            "left" => {
                self.move_cursor(-1);
                Outcome::None
            }
            "right" => {
                self.move_cursor(1);
                Outcome::None
            }
            // the date layout's Today key: the local date replaces the text (6.0)
            "today" if self.layout == Layout::Date => {
                let d = self.today.clone().unwrap_or_else(local_today);
                if d.is_empty() {
                    return Outcome::None;
                }
                self.chars = d.chars().collect();
                self.cursor = self.chars.len();
                self.error.clear();
                Outcome::Edited
            }
            // "lang" and anything unknown (a newer theme or an extension) do nothing
            _ => Outcome::None,
        }
    }

    /// The key rows for the current page and layout.
    pub fn keys(&self) -> Vec<OskRow> {
        if !self.active {
            return Vec::new();
        }
        match self.page {
            Page::Alpha => self.alpha_rows(),
            Page::Symbols => self.symbol_rows(),
            Page::Numeric => self.numeric_rows(),
        }
    }

    /// 1.21 `TextEntry.pad-grid`: the typing keys of the page, as the host's rule makes them (lco-core `osk`).
    pub fn pad_grid(&self) -> Vec<OskRow> {
        self.grid(|plan| plan)
    }

    /// 1.49 `TextEntry.type-grid`: the same keys, the letters in the order of a typewriter.
    pub fn type_grid(&self) -> Vec<OskRow> {
        let (layout, upper) = (self.layout.as_str(), self.upper());
        self.grid(|plan| lco_core::osk::type_plan(plan, layout, upper))
    }

    fn grid(
        &self,
        then: impl FnOnce(lco_core::osk::GridPlan) -> lco_core::osk::GridPlan,
    ) -> Vec<OskRow> {
        let rows: Vec<Vec<OskKey>> = self.keys().into_iter().map(|r| r.keys).collect();
        let plan = then(lco_core::osk::grid_plan(
            self.page.as_str(),
            self.layout.as_str(),
            self.upper(),
            rows.len(),
            |r| rows[r].len(),
            |r, c| matches!(rows[r][c].kind.as_str(), "char" | "other"),
            |r, c| rows[r][c].action.clone(),
        ));
        lco_core::osk::build_grid(&plan, &rows, |c| {
            let c = c.to_string();
            key(&c, &format!("char:{c}"), 1, "char")
        })
        .into_iter()
        .map(row)
        .collect()
    }

    /// 1.21 `TextEntry.side-keys`: the six keys at the sides of the pad keyboard (lco-core `osk::side_keys`). This
    /// keyboard never types into a web page, so the Done key keeps the theme's own word.
    pub fn side_keys(&self) -> Vec<OskKey> {
        lco_core::osk::side_keys(
            self.layout.as_str(),
            self.page.as_str(),
            self.multiline,
            self.shift,
            self.caps,
            "",
        )
        .into_iter()
        .map(|k| OskKey {
            label: k.label,
            action: k.action,
            wide: i32::from(k.wide),
            kind: k.kind.into(),
            enabled: k.enabled,
            active: k.active,
        })
        .collect()
    }

    fn controls(&self, first: OskKey) -> OskRow {
        row(vec![
            first,
            key("Space", "space", 5, "space"),
            key("\u{2190}", "left", 1, "move"),
            key("\u{2192}", "right", 1, "move"),
            key("Clear", "clear", 2, "clear"),
            key("Done", "done", 2, "done"),
        ])
    }

    fn alpha_rows(&self) -> Vec<OskRow> {
        let up = self.upper();
        let case = |c: char| if up { c.to_ascii_uppercase() } else { c };
        let mut r1: Vec<OskKey> = "1234567890".chars().map(ch).collect();
        r1.push(key("\u{232b}", "backspace", 2, "backspace"));
        let r2: Vec<OskKey> = "qwertyuiop".chars().map(|c| ch(case(c))).collect();
        let mut r3: Vec<OskKey> = "asdfghjkl".chars().map(|c| ch(case(c))).collect();
        r3.push(ch(match self.layout {
            Layout::Email => '@',
            Layout::Url | Layout::Path => '/',
            _ => '-',
        }));
        let mut shift = key("\u{21e7}", "shift", 2, "shift");
        shift.active = up;
        let mut r4 = vec![shift];
        r4.extend("zxcvbnm".chars().map(|c| ch(case(c))));
        r4.push(ch(match self.layout {
            Layout::Path => '_',
            _ => ',',
        }));
        r4.push(ch('.'));
        // the language key of the contract is not offered in this build
        let mut r5 = vec![key("?123", "symbols", 2, "symbols")];
        r5.extend(
            self.controls(key("", "", 0, "other"))
                .keys
                .into_iter()
                .skip(1),
        );
        vec![row(r1), row(r2), row(r3), row(r4), row(r5)]
    }

    fn symbol_rows(&self) -> Vec<OskRow> {
        let mk = |s: &str| row(s.chars().map(ch).collect());
        let mut r1: Vec<OskKey> = PUNCT_1.chars().map(ch).collect();
        r1.push(key("\u{232b}", "backspace", 2, "backspace"));
        vec![
            row(r1),
            mk(PUNCT_2),
            mk(PUNCT_3),
            row({
                let mut v: Vec<OskKey> = "0123456789".chars().map(ch).collect();
                v.push(key("ABC", "alpha", 2, "symbols"));
                v
            }),
            self.controls(key("ABC", "alpha", 2, "symbols")),
        ]
    }

    fn numeric_rows(&self) -> Vec<OskRow> {
        let mut rows = Vec::new();
        let digits = |s: &str| row(s.chars().map(ch).collect());
        rows.push(digits("123"));
        rows.push(digits("456"));
        rows.push(digits("789"));
        let mut r4 = vec![
            ch(match self.layout {
                Layout::Hex => '#',
                // a date has no point (6.0: 0 to 9, `-`, backspace, Today)
                Layout::Date => '-',
                _ => '.',
            }),
            ch('0'),
        ];
        r4.push(key("\u{232b}", "backspace", 1, "backspace"));
        rows.push(row(r4));
        if self.layout == Layout::Hex {
            rows.push(digits("abcdef"));
        } else if self.layout == Layout::Date {
            // 6.0: the date layout has 0 to 9, `-`, backspace and Today (the local date)
            rows.push(row(vec![key("Today", "today", 2, "other")]));
        } else if self.layout == Layout::Number {
            rows.push(row(vec![ch('-')]));
        }
        let mut last = vec![
            key("Clear", "clear", 1, "clear"),
            key("Done", "done", 2, "done"),
        ];
        if !matches!(self.layout, Layout::Number | Layout::Hex | Layout::Date) {
            last.insert(0, key("ABC", "alpha", 1, "symbols"));
        }
        rows.push(row(last));
        rows
    }
}

/// The value a keyboard opens with. Private-use characters already in the value are kept (a
/// glyph from an icon font is legal data): only typing filters them.
fn sanitize(s: &str, layout: Layout) -> Vec<char> {
    let mut out: Vec<char> = Vec::new();
    for c in s.chars() {
        if accepts(layout, c, &out, out.len(), false) {
            out.push(c);
        }
    }
    out
}

/// May `c` be inserted into `existing` at `at` for this layout? `typed`: the character came
/// from a key or a paste, not from the value the keyboard opened with.
fn accepts(layout: Layout, c: char, existing: &[char], at: usize, typed: bool) -> bool {
    // control characters, and (typed only) the private-use block: Slint sends F-keys, arrows,
    // Insert and the like as characters of U+F700..U+F8FF, which must never end up in a value
    if c.is_control() || (typed && ('\u{e000}'..='\u{f8ff}').contains(&c)) {
        return false;
    }
    match layout {
        Layout::Number => match c {
            '0'..='9' => true,
            '.' => !existing.contains(&'.'),
            '-' => at == 0 && !existing.contains(&'-'),
            _ => false,
        },
        Layout::Date => c.is_ascii_digit() || c == '-',
        Layout::Hex => match c {
            '#' => existing.is_empty(),
            c => c.is_ascii_hexdigit() && existing.len() < 9,
        },
        _ => true,
    }
}

fn validate(layout: Layout, v: &str) -> Option<String> {
    match layout {
        Layout::Hex => {
            let digits = v.strip_prefix('#').unwrap_or(v);
            if (digits.len() == 6 || digits.len() == 8)
                && digits.chars().all(|c| c.is_ascii_hexdigit())
            {
                None
            } else {
                Some("Use 6 or 8 hex digits, like #1a2b3c".into())
            }
        }
        Layout::Number => {
            if v.parse::<f64>().is_ok_and(f64::is_finite) {
                None
            } else {
                Some("Enter a number".into())
            }
        }
        // empty is no date: the owner decides what that means (a rule refuses it at OK)
        Layout::Date if !v.is_empty() && !lco_state::organize::is_partial_date(v) => {
            Some(DATE_ERROR.into())
        }
        _ => None,
    }
}

#[cfg(test)]
#[path = "textentry_tests.rs"]
mod tests;
