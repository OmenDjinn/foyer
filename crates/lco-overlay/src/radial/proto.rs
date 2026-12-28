//! The radial overlay's wire protocol: one JSON object per line, console to overlay only (the sending side is
//! `lco_desktop::radial_client`; the lines are given in design section 6):
//! `{"op":"open","menu":{"name","entries":[{"label"}],"center_cancel","size","opacity"},"output":"DP-1"}`,
//! `{"op":"sel","i":3|null}`, `{"op":"fire","i":3}`, `{"op":"close"}`.
//! The parser is forgiving about fields it does not know and strict about what it draws: a line that is not one of
//! these four (or an open with fewer than 2 or more than 12 entries) is dropped, never half applied.
//! SPDX-License-Identifier: GPL-3.0-only

use serde_json::Value;

/// Most slices a menu has (the console's `MAX_ENTRIES`).
pub const MAX_ENTRIES: usize = 12;
/// Fewest slices that make a menu.
pub const MIN_ENTRIES: usize = 2;
/// A line longer than this is garbage and is skipped to its newline.
pub const MAX_LINE: usize = 64 * 1024;
/// Longest label or name drawn, in characters.
const MAX_TEXT: usize = 48;

/// One menu as the overlay draws it.
#[derive(Debug, Clone, PartialEq)]
pub struct Menu {
    /// Shown in the centre while nothing is selected.
    pub name: String,
    /// One per slice, slice 0 on top, clockwise.
    pub labels: Vec<String>,
    /// The centre is the cancel zone.
    pub center_cancel: bool,
    /// Fraction of the output's shorter side, 0.1 to 1.
    pub size: f32,
    /// 0.3 to 1.
    pub opacity: f32,
}

/// One message from the console.
#[derive(Debug, Clone, PartialEq)]
pub enum Msg {
    /// Show a menu (on the connector `output` when it is known).
    Open { menu: Menu, output: Option<String> },
    /// The selected slice changed.
    Sel(Option<u8>),
    /// Slice `i` was chosen: flash, then close.
    Fire(u8),
    /// Close without choosing.
    Close,
}

fn text(v: Option<&Value>) -> String {
    let s: String = v
        .and_then(Value::as_str)
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_TEXT)
        .collect();
    s.trim().to_string()
}

fn fraction(v: Option<&Value>, default: f32, lo: f32, hi: f32) -> f32 {
    match v.and_then(Value::as_f64) {
        Some(x) if x.is_finite() => (x as f32).clamp(lo, hi),
        _ => default,
    }
}

fn index(v: Option<&Value>) -> Option<u8> {
    v.and_then(Value::as_u64).and_then(|n| u8::try_from(n).ok())
}

/// The message of one line, or `None` for anything else.
pub fn parse_line(line: &str) -> Option<Msg> {
    let v: Value = serde_json::from_str(line.trim()).ok()?;
    match v.get("op")?.as_str()? {
        "open" => {
            let m = v.get("menu")?;
            let entries = m.get("entries")?.as_array()?;
            if !(MIN_ENTRIES..=MAX_ENTRIES).contains(&entries.len()) {
                return None;
            }
            let labels = entries.iter().map(|e| text(e.get("label"))).collect();
            let output = v
                .get("output")
                .and_then(Value::as_str)
                .filter(|o| !o.is_empty())
                .map(str::to_string);
            Some(Msg::Open {
                menu: Menu {
                    name: text(m.get("name")),
                    labels,
                    center_cancel: m
                        .get("center_cancel")
                        .and_then(Value::as_bool)
                        .unwrap_or(true),
                    size: fraction(m.get("size"), 0.4, 0.1, 1.0),
                    opacity: fraction(m.get("opacity"), 0.9, 0.3, 1.0),
                },
                output,
            })
        }
        "sel" => match v.get("i") {
            None | Some(Value::Null) => Some(Msg::Sel(None)),
            i => index(i).map(|i| Msg::Sel(Some(i))),
        },
        "fire" => index(v.get("i")).map(Msg::Fire),
        "close" => Some(Msg::Close),
        _ => None,
    }
}

/// Bytes in, whole lines out (a socket delivers them in any pieces).
#[derive(Default)]
pub struct Lines {
    buf: Vec<u8>,
    /// the current line is over [`MAX_LINE`]: skip to its end
    skipping: bool,
}

impl Lines {
    /// Feed bytes; the complete lines (without the newline) that they finished.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<String> {
        let mut out = Vec::new();
        for &b in bytes {
            if b == b'\n' {
                if !self.skipping {
                    out.push(String::from_utf8_lossy(&self.buf).into_owned());
                }
                self.buf.clear();
                self.skipping = false;
            } else if !self.skipping {
                if self.buf.len() >= MAX_LINE {
                    self.buf.clear();
                    self.skipping = true;
                } else {
                    self.buf.push(b);
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPEN: &str = r#"{"op":"open","menu":{"name":"Tools","entries":[{"label":"Map"},{"label":"Bag"},{"label":"Heal"}],"center_cancel":false,"size":0.5,"opacity":0.8},"output":"DP-1"}"#;

    #[test]
    fn open_parses_every_field() {
        let Some(Msg::Open { menu, output }) = parse_line(OPEN) else {
            panic!("not an open")
        };
        assert_eq!(menu.name, "Tools");
        assert_eq!(menu.labels, ["Map", "Bag", "Heal"]);
        assert!(!menu.center_cancel);
        assert_eq!((menu.size, menu.opacity), (0.5, 0.8));
        assert_eq!(output.as_deref(), Some("DP-1"));
    }

    #[test]
    fn open_defaults_clamps_and_drops_what_is_not_a_menu() {
        let line = r#"{"op":"open","menu":{"entries":[{"label":"A"},{"label":" B\u0007 "}],"size":9,"opacity":0.01,"future":1},"x":2}"#;
        let Some(Msg::Open { menu, output }) = parse_line(line) else {
            panic!()
        };
        assert_eq!(menu.name, "");
        assert_eq!(menu.labels, ["A", "B"]);
        assert!(menu.center_cancel, "the default");
        assert_eq!((menu.size, menu.opacity), (1.0, 0.3));
        assert_eq!(output, None);
        // too few and too many entries, no menu, no entries
        let n = |k: usize| {
            let e = vec![r#"{"label":"x"}"#; k].join(",");
            format!(r#"{{"op":"open","menu":{{"entries":[{e}]}}}}"#)
        };
        assert!(parse_line(&n(1)).is_none());
        assert!(parse_line(&n(2)).is_some());
        assert!(parse_line(&n(12)).is_some());
        assert!(parse_line(&n(13)).is_none());
        assert!(parse_line(r#"{"op":"open"}"#).is_none());
        assert!(parse_line(r#"{"op":"open","menu":{"entries":"no"}}"#).is_none());
        // a long label is cut, not refused
        let long = "w".repeat(500);
        let l = format!(
            r#"{{"op":"open","menu":{{"entries":[{{"label":"{long}"}},{{"label":"b"}}]}}}}"#
        );
        let Some(Msg::Open { menu, .. }) = parse_line(&l) else {
            panic!()
        };
        assert_eq!(menu.labels[0].chars().count(), MAX_TEXT);
    }

    #[test]
    fn sel_fire_close() {
        assert_eq!(parse_line(r#"{"op":"sel","i":3}"#), Some(Msg::Sel(Some(3))));
        assert_eq!(parse_line(r#"{"op":"sel","i":null}"#), Some(Msg::Sel(None)));
        assert_eq!(parse_line(r#"{"op":"sel"}"#), Some(Msg::Sel(None)));
        assert_eq!(parse_line(r#"{"op":"sel","i":-1}"#), None);
        assert_eq!(parse_line(r#"{"op":"sel","i":300}"#), None);
        assert_eq!(parse_line(r#"{"op":"sel","i":"a"}"#), None);
        assert_eq!(parse_line(r#"{"op":"fire","i":3}"#), Some(Msg::Fire(3)));
        assert_eq!(parse_line(r#"{"op":"fire"}"#), None);
        assert_eq!(parse_line(r#"{"op":"close"}"#), Some(Msg::Close));
        assert_eq!(parse_line(r#" {"op":"close"} "#), Some(Msg::Close));
    }

    #[test]
    fn garbage_is_ignored() {
        for g in [
            "",
            "   ",
            "close",
            "{",
            "[]",
            "null",
            "42",
            r#"{"op":"nope"}"#,
            r#"{"op":7}"#,
            r#"{"op":null}"#,
            r#"{"Op":"close"}"#,
            "\u{0}\u{1}\u{2}",
        ] {
            assert_eq!(parse_line(g), None, "{g:?}");
        }
    }

    #[test]
    fn lines_come_out_whole_whatever_the_pieces() {
        let mut l = Lines::default();
        assert!(l.push(b"{\"op\":\"clo").is_empty());
        assert_eq!(
            l.push(b"se\"}\n{\"op\":\"sel\",\"i\":1}\n{\"op"),
            [r#"{"op":"close"}"#, r#"{"op":"sel","i":1}"#]
        );
        assert_eq!(l.push(b"\":\"close\"}\n"), [r#"{"op":"close"}"#]);
        // an empty line is a line (the parser drops it)
        assert_eq!(l.push(b"\n"), [""]);
    }

    #[test]
    fn a_huge_line_is_skipped_to_its_newline_and_the_next_one_is_read() {
        let mut l = Lines::default();
        let junk = vec![b'x'; MAX_LINE * 3];
        assert!(l.push(&junk).is_empty());
        assert!(l.push(b"more junk").is_empty());
        assert_eq!(l.push(b"\n{\"op\":\"close\"}\n"), [r#"{"op":"close"}"#]);
    }

    #[test]
    fn the_console_sends_what_this_parses() {
        // the real sender's lines (crates/lco-desktop/src/radial_client.rs)
        use lco_desktop::radial_client::{EntrySpec, MenuSpec, Msg as Out};
        let spec = MenuSpec {
            name: "Tools".into(),
            entries: vec![
                EntrySpec { label: "A".into() },
                EntrySpec { label: "B".into() },
            ],
            center_cancel: true,
            size: 0.4,
            opacity: 0.9,
        };
        let open = Out::Open {
            menu: spec,
            output: Some("DP-2".into()),
        };
        let Some(Msg::Open { menu, output }) = parse_line(&open.to_line()) else {
            panic!("the console's open line was refused")
        };
        assert_eq!(menu.labels, ["A", "B"]);
        assert_eq!((menu.size, menu.opacity), (0.4, 0.9));
        assert_eq!(output.as_deref(), Some("DP-2"));
        assert_eq!(
            parse_line(&Out::Sel(Some(1)).to_line()),
            Some(Msg::Sel(Some(1)))
        );
        assert_eq!(parse_line(&Out::Sel(None).to_line()), Some(Msg::Sel(None)));
        assert_eq!(parse_line(&Out::Fire(1).to_line()), Some(Msg::Fire(1)));
        assert_eq!(parse_line(&Out::Close.to_line()), Some(Msg::Close));
    }
}
