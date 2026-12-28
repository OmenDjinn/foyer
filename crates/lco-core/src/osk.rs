//! The on-screen keyboard's text, shared by the console and the in-game overlay: what is being typed, where
//! its cursor is, and the keys of each page. A theme draws the keys (`TextEntry.keys`) and sends each press
//! back by its action word; everything a press does is worked out here.
//! SPDX-License-Identifier: GPL-3.0-only

/// The page of letters.
pub const ALPHA: &str = "alpha";
/// The page of symbols and digits.
pub const SYMBOLS: &str = "symbols";

/// A text being typed on the keyboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// who the text is for: a form row, `search`, the web browser's address
    pub owner: String,
    /// the text, one char at a time
    pub value: Vec<char>,
    /// where the next char goes, `0..=value.len()`
    pub cursor: usize,
    /// the next letter is a capital (one letter only)
    pub shift: bool,
    /// [`ALPHA`] or [`SYMBOLS`]
    pub page: &'static str,
}

impl Entry {
    /// A text that starts as `text`, the cursor at its end, on the page of letters.
    pub fn new(owner: &str, text: &str) -> Entry {
        let value: Vec<char> = text.chars().collect();
        Entry {
            owner: owner.to_owned(),
            cursor: value.len(),
            value,
            shift: false,
            page: ALPHA,
        }
    }

    /// The whole text.
    pub fn text(&self) -> String {
        self.value.iter().collect()
    }

    /// The text before the cursor.
    pub fn before(&self) -> String {
        self.value[..self.cursor.min(self.value.len())]
            .iter()
            .collect()
    }

    /// Put `c` at the cursor while the text is shorter than `most`.
    fn put(&mut self, c: char, most: usize) {
        if self.value.len() < most {
            self.value.insert(self.cursor, c);
            self.cursor += 1;
        }
    }

    /// Text typed on a real keyboard or pasted: control chars are left out, the shift stays as it is.
    pub fn type_text(&mut self, t: &str, most: usize) {
        for c in t.chars().filter(|c| !c.is_control()) {
            self.put(c, most);
        }
    }

    /// The cursor moves `d` chars, never past either end.
    pub fn move_by(&mut self, d: i64) {
        self.cursor = (self.cursor as i64 + d).clamp(0, self.value.len() as i64) as usize;
    }

    /// A key of the keyboard, by its action word (`char:<c>`, `space`, `backspace`, `delete`, `left`,
    /// `right`, `clear`, `shift`, `symbols`, `alpha`). `done` is not one of them: the caller commits.
    /// False for a word it does not know.
    pub fn press(&mut self, k: &str, most: usize) -> bool {
        match k {
            "space" => self.put(' ', most),
            "backspace" => {
                if self.cursor > 0 {
                    self.cursor -= 1;
                    self.value.remove(self.cursor);
                }
            }
            "delete" => {
                if self.cursor < self.value.len() {
                    self.value.remove(self.cursor);
                }
            }
            "left" => self.move_by(-1),
            "right" => self.move_by(1),
            "clear" => {
                self.value.clear();
                self.cursor = 0;
            }
            "shift" => self.shift = !self.shift,
            "symbols" => self.page = SYMBOLS,
            "alpha" => self.page = ALPHA,
            k => {
                let Some(t) = k.strip_prefix("char:") else {
                    return false;
                };
                for c in t.chars() {
                    self.put(c, most);
                }
                self.shift = false;
            }
        }
        true
    }
}

/// One key of a row, as `OskKey` gives it to a theme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    /// what the key shows
    pub label: String,
    /// the word its press sends back
    pub action: String,
    /// how many key widths it takes
    pub wide: u8,
    /// `char`, `backspace`, `shift`, `symbols`, `space`, `move`, `clear` or `done`
    pub kind: &'static str,
    /// a key that is on (the shift while it is)
    pub active: bool,
    /// false where the key does nothing on this page or layout (the rows' keys are always on)
    pub enabled: bool,
}

fn key(label: &str, action: &str, wide: u8, kind: &'static str, shift: bool) -> Key {
    Key {
        label: label.to_owned(),
        action: action.to_owned(),
        wide,
        kind,
        active: kind == "shift" && shift,
        enabled: true,
    }
}

fn ch(c: char) -> Key {
    key(&c.to_string(), &format!("char:{c}"), 1, "char", false)
}

/// The five rows of a page, as the app's own keyboard has them (lco-ui `api/textentry.rs`): on the page of
/// letters the shift makes them capitals, and an address (`url`) has `/` where a text has `-`.
pub fn rows(page: &str, shift: bool, url: bool) -> Vec<Vec<Key>> {
    let line = |t: &str| {
        t.chars()
            .map(|c| ch(if shift { c.to_ascii_uppercase() } else { c }))
            .collect::<Vec<Key>>()
    };
    let plus = |mut v: Vec<Key>, k: Key| {
        v.push(k);
        v
    };
    let tail = |first: Key| {
        vec![
            first,
            key("Space", "space", 5, "space", shift),
            key("\u{2190}", "left", 1, "move", shift),
            key("\u{2192}", "right", 1, "move", shift),
            key("Clear", "clear", 2, "clear", shift),
            key("Done", "done", 2, "done", shift),
        ]
    };
    let erase = || key("\u{232b}", "backspace", 2, "backspace", shift);
    if page == ALPHA {
        let mut four = vec![key("\u{21e7}", "shift", 2, "shift", shift)];
        four.extend(line("zxcvbnm,."));
        vec![
            plus(line("1234567890"), erase()),
            line("qwertyuiop"),
            plus(line("asdfghjkl"), ch(if url { '/' } else { '-' })),
            four,
            tail(key("?123", "symbols", 2, "symbols", shift)),
        ]
    } else {
        let p = |t: &str| t.chars().map(ch).collect::<Vec<Key>>();
        vec![
            plus(p("!@#$%^&*()"), erase()),
            p("-_=+[]{}\\|"),
            p(";:'\",.<>/?~`"),
            plus(p("0123456789"), key("ABC", "alpha", 2, "symbols", shift)),
            tail(key("ABC", "alpha", 2, "symbols", shift)),
        ]
    }
}

/// The six keys at the sides of the pad keyboard (`TextEntry.side-keys`): 0 cursor left, 1 symbols or
/// letters, 2 capitals, 3 cursor right, 4 clear or new line, 5 done. Labels are translated; a key that does
/// nothing here is not `enabled`; key 2 is `active` while capitals are on.
pub fn side_keys(
    layout: &str,
    page: &str,
    multiline: bool,
    shift: bool,
    caps: bool,
    done_label: &str,
) -> Vec<Key> {
    use crate::ui_words::tr;
    let numbers = matches!(layout, "number" | "hex" | "date");
    let alpha = page == ALPHA;
    let side = |label: &str, action: &str, kind: &'static str, enabled: bool, active: bool| Key {
        label: tr(label),
        action: action.to_owned(),
        wide: 1,
        kind,
        active,
        enabled,
    };
    vec![
        side("Cursor", "left", "move", true, false),
        side(
            if alpha { "Symbols" } else { "Letters" },
            if alpha { SYMBOLS } else { ALPHA },
            "symbols",
            !numbers,
            false,
        ),
        side("Caps", "shift", "shift", alpha, shift || caps),
        side("Cursor", "right", "move", true, false),
        if multiline {
            side("New line", "enter", "other", true, false)
        } else {
            side("Clear", "clear", "clear", true, false)
        },
        side(
            if done_label.is_empty() {
                "Done"
            } else {
                done_label
            },
            "done",
            "done",
            true,
            false,
        ),
    ]
}

/// What the typing keys of a page are (`TextEntry.pad-grid`): the host's own QWERTY letters become the
/// console's grid, any other rows lose the keys at their edges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GridPlan {
    /// the console's letters, four rows of ten, already cased
    Letters(Vec<Vec<char>>),
    /// per kept row of the source: where its typing keys start and how many there are
    Slices(Vec<(usize, usize)>),
}

/// The console's letter grid: a to z, the digits at the right, then `- @ _ 0 .` (`@` is `/` for an
/// address or a path).
pub fn letter_grid(layout: &str, upper: bool) -> Vec<Vec<char>> {
    let at = if matches!(layout, "url" | "path") {
        '/'
    } else {
        '@'
    };
    ["abcdefg123", "hijklmn456", "opqrstu789", "vwxyz-@_0."]
        .iter()
        .map(|r| {
            r.chars()
                .map(|c| if c == '@' { at } else { c })
                .map(|c| if upper { c.to_ascii_uppercase() } else { c })
                .collect()
        })
        .collect()
}

/// The letters of `TextEntry.type-grid` (1.49), in the order of a typewriter: the digits, then q to m, ten keys in every row. The last key
/// of the third row is what the value wants: `/` in an address or a path, `@` in an e-mail address or a password, else `'`.
pub fn type_letters(layout: &str, upper: bool) -> Vec<Vec<char>> {
    let (third, fourth) = match layout {
        "url" | "path" => ("asdfghjkl/", "zxcvbnm._-"),
        "email" | "password" => ("asdfghjkl@", "zxcvbnm._-"),
        _ => ("asdfghjkl'", "zxcvbnm,.-"),
    };
    ["1234567890", "qwertyuiop", third, fourth]
        .iter()
        .map(|r| {
            r.chars()
                .map(|c| if upper { c.to_ascii_uppercase() } else { c })
                .collect()
        })
        .collect()
}

/// The plan of `pad-grid` made into the one of `type-grid`: the same keys, the letters of the console in a typewriter's order.
pub fn type_plan(plan: GridPlan, layout: &str, upper: bool) -> GridPlan {
    match plan {
        GridPlan::Letters(_) => GridPlan::Letters(type_letters(layout, upper)),
        other => other,
    }
}

/// The rule behind `pad-grid`, for any host's key type: `rows` rows, `len(r)` keys in a row, `is_char(r, c)`
/// whether a key types (kind `char` or `other`), `action(r, c)` its action word. `upper`: shift or caps.
pub fn grid_plan(
    page: &str,
    layout: &str,
    upper: bool,
    rows: usize,
    len: impl Fn(usize) -> usize,
    is_char: impl Fn(usize, usize) -> bool,
    action: impl Fn(usize, usize) -> String,
) -> GridPlan {
    let first = |r: usize| usize::from(len(r) > 0 && !is_char(r, 0));
    let of_row = |r: usize| {
        let n = len(r);
        if n == 0 || (!is_char(r, 0) && (n < 2 || !is_char(r, 1))) {
            return 0;
        }
        (n - first(r)).saturating_sub(usize::from(!is_char(r, n - 1)))
    };
    // the app's English letters stand in the console's order; other alphabets as the app gives them
    if page == ALPHA && rows == 5 && of_row(1) == 10 && action(1, 0).to_lowercase() == "char:q" {
        return GridPlan::Letters(letter_grid(layout, upper));
    }
    let lines = if rows == 0 {
        0
    } else if of_row(rows - 1) > 0 {
        rows
    } else {
        rows - 1
    };
    GridPlan::Slices((0..lines).map(|r| (first(r), of_row(r))).collect())
}

/// A plan carried out on rows of any key type; `letter` makes the key of a grid letter.
pub fn build_grid<K: Clone>(
    plan: &GridPlan,
    rows: &[Vec<K>],
    letter: impl Fn(char) -> K,
) -> Vec<Vec<K>> {
    match plan {
        GridPlan::Letters(g) => g
            .iter()
            .map(|r| r.iter().map(|&c| letter(c)).collect())
            .collect(),
        GridPlan::Slices(s) => s
            .iter()
            .enumerate()
            .map(|(r, &(from, n))| rows[r][from..from + n].to_vec())
            .collect(),
    }
}

fn plan_of(page: &str, layout: &str, shift_or_caps: bool, rows: &[Vec<Key>]) -> GridPlan {
    grid_plan(
        page,
        layout,
        shift_or_caps,
        rows.len(),
        |r| rows[r].len(),
        |r, c| matches!(rows[r][c].kind, "char" | "other"),
        |r, c| rows[r][c].action.clone(),
    )
}

fn grid_of(plan: &GridPlan, rows: &[Vec<Key>]) -> Vec<Vec<Key>> {
    build_grid(plan, rows, |c| {
        let c = c.to_string();
        Key {
            action: format!("char:{c}"),
            label: c,
            wide: 1,
            kind: "char",
            active: false,
            enabled: true,
        }
    })
}

/// `TextEntry.pad-grid` for this host's rows (`shift_or_caps`: the letters are capitals).
pub fn pad_grid(page: &str, layout: &str, shift_or_caps: bool, rows: &[Vec<Key>]) -> Vec<Vec<Key>> {
    grid_of(&plan_of(page, layout, shift_or_caps, rows), rows)
}

/// `TextEntry.type-grid` (1.49) for this host's rows: [`pad_grid`] with the letters in the order of a typewriter.
pub fn type_grid(
    page: &str,
    layout: &str,
    shift_or_caps: bool,
    rows: &[Vec<Key>],
) -> Vec<Vec<Key>> {
    let plan = plan_of(page, layout, shift_or_caps, rows);
    grid_of(&type_plan(plan, layout, shift_or_caps), rows)
}

#[cfg(test)]
#[path = "osk_tests.rs"]
mod tests;
