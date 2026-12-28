//! The `--steps` file: one instruction per line, to drive a run without a mouse. No GTK here. SPDX-License-Identifier: GPL-3.0-only

use lco_setup::model::{PAGES, PageId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Page(PageId),
    Run(String),
    /// Until the shell is at its prompt and nothing of the wizard's is under way; seconds at most.
    WaitIdle(u64),
    /// Milliseconds.
    Wait(u64),
    /// Text for the terminal: `\n` is Enter, `\t`, `\\` and `\xNN` work too.
    Type(String),
    /// Clicks the button with this label (an accessible name counts too).
    Press(String),
    Picture(String),
    Dump(String),
    /// Gives the keyboard focus to the control with this name.
    Focus(String),
    /// Puts text into a field, as typing would, without confirming it.
    Entry(String, String),
    /// Confirms a field (Enter).
    Activate(String),
    /// Scrolls the page to this many pixels from the top.
    Scroll(u32),
    /// Moves the focus forward this many times, noting each stop.
    Tab(u32),
    Key(String),
    /// Draws the window at another size.
    Size(i32, i32),
    /// What is on screen is drawn again, as after a change of state.
    Redraw,
    Quit,
}

pub fn page_named(name: &str) -> Option<PageId> {
    let slug = |s: &str| {
        s.chars()
            .filter(|c| c.is_alphanumeric())
            .collect::<String>()
            .to_lowercase()
    };
    let want = slug(name);
    PAGES.into_iter().find(|p| slug(p.name()) == want)
}

pub fn parse_size(text: &str) -> Option<(i32, i32)> {
    let (w, h) = text.split_once('x')?;
    let (w, h) = (w.parse().ok()?, h.parse().ok()?);
    (w > 0 && h > 0).then_some((w, h))
}

pub fn unescape(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('x') => {
                let hex: String = chars.by_ref().take(2).collect();
                if let Ok(b) = u8::from_str_radix(&hex, 16) {
                    out.push(b as char);
                }
            }
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

pub fn parse(text: &str) -> Result<Vec<Step>, String> {
    let mut steps = Vec::new();
    for (at, line) in text.lines().enumerate() {
        let line = line.trim_start();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (verb, rest) = line.split_once(' ').unwrap_or((line, ""));
        let bad = || format!("line {}: cannot read \"{line}\"", at + 1);
        let need = || {
            if rest.is_empty() {
                Err(bad())
            } else {
                Ok(rest.to_string())
            }
        };
        let number = || rest.trim().parse::<u64>().map_err(|_| bad());
        steps.push(match verb {
            "page" => Step::Page(page_named(rest).ok_or_else(bad)?),
            "run" => Step::Run(need()?),
            "wait-idle" => Step::WaitIdle(number()?),
            "wait" => Step::Wait(number()?),
            "type" => Step::Type(unescape(&need()?)),
            "press" => Step::Press(need()?),
            "picture" => Step::Picture(need()?),
            "dump" => Step::Dump(need()?),
            "focus" => Step::Focus(need()?),
            "entry" => {
                let (id, typed) = rest.split_once(' ').ok_or_else(bad)?;
                Step::Entry(id.into(), typed.into())
            }
            "activate" => Step::Activate(need()?),
            "scroll" => Step::Scroll(number()? as u32),
            "tab" => Step::Tab(number()? as u32),
            "key" => Step::Key(need()?),
            "size" => {
                let (w, h) = parse_size(rest).ok_or_else(bad)?;
                Step::Size(w, h)
            }
            "redraw" => Step::Redraw,
            "quit" => Step::Quit,
            _ => return Err(bad()),
        });
    }
    Ok(steps)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_run() {
        let steps = parse(
            "# a note\npage Steam add-on\npage in-game overlay\nrun sh:(exit 3)\nwait-idle 5\ntype ls\\n\\x03\npress Run\nentry art abc def\nsize 1000x640\nquit\n",
        )
        .unwrap();
        assert_eq!(
            steps,
            [
                Step::Page(PageId::SteamAddon),
                Step::Page(PageId::Overlay),
                Step::Run("sh:(exit 3)".into()),
                Step::WaitIdle(5),
                Step::Type("ls\r\u{3}".into()),
                Step::Press("Run".into()),
                Step::Entry("art".into(), "abc def".into()),
                Step::Size(1000, 640),
                Step::Quit,
            ]
        );
    }

    #[test]
    fn says_which_line_is_wrong() {
        assert!(
            parse("quit\npage nowhere")
                .unwrap_err()
                .starts_with("line 2")
        );
        assert!(parse("jump").is_err());
        assert!(parse("wait-idle soon").is_err());
        assert_eq!(parse_size("0x5"), None);
    }
}
