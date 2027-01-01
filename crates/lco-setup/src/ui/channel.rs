//! The shell's private report channel and the little text jobs around it. No GTK here. SPDX-License-Identifier: GPL-3.0-only

/// The longest part of a command line a report carries (one write to a pipe stays whole below 4096 bytes).
pub const LINE_KEPT: usize = 900;

/// What bash writes before each prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// The number of the last history entry: it grows when a line was run.
    pub number: u64,
    pub code: i32,
    pub line: String,
}

/// Cuts the stream from the fifo into reports: `number TAB code TAB line NUL`.
#[derive(Default)]
pub struct Splitter {
    held: Vec<u8>,
}

impl Splitter {
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Report> {
        self.held.extend_from_slice(bytes);
        let mut out = Vec::new();
        while let Some(end) = self.held.iter().position(|b| *b == 0) {
            let record: Vec<u8> = self.held.drain(..=end).collect();
            if let Some(r) = parse(&record[..record.len() - 1]) {
                out.push(r);
            }
        }
        out
    }
}

fn parse(record: &[u8]) -> Option<Report> {
    let text = String::from_utf8_lossy(record);
    let mut parts = text.splitn(3, '\t');
    Some(Report {
        number: parts.next()?.parse().ok()?,
        code: parts.next()?.parse().ok()?,
        line: parts.next()?.to_string(),
    })
}

/// What a report means.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The first prompt of a shell.
    Ready,
    /// The wizard's line is done.
    Ours(i32),
    /// A line the user typed is done.
    Users(i32),
    /// A new prompt without a line (Enter on nothing, Ctrl+C at the prompt).
    Nothing,
}

/// `last` is the history number of the report before; `typed` the wizard's line that is under way.
pub fn classify(report: &Report, last: &mut Option<u64>, typed: Option<&str>) -> Kind {
    let before = last.replace(report.number);
    match before {
        None => Kind::Ready,
        Some(n) if n == report.number => Kind::Nothing,
        Some(_) => match typed {
            Some(t) if same_line(t, &report.line) => Kind::Ours(report.code),
            _ => Kind::Users(report.code),
        },
    }
}

fn same_line(typed: &str, reported: &str) -> bool {
    let cut: String = typed.trim_start().chars().take(LINE_KEPT).collect();
    cut.trim_end() == reported.trim_end()
}

/// One word for a shell line, whatever is in it.
pub fn quote(word: &str) -> String {
    format!("'{}'", word.replace('\'', r"'\''"))
}

/// The shell's start file. It reads nothing of the user's and reports to `fifo` before each prompt. While the file `hold` is there
/// it tells sudo every 50 s that it is still in use; that ends with this file, which goes when the window does.
pub fn rcfile(fifo: &str, hold: &str) -> String {
    let (fifo, hold) = (quote(fifo), quote(hold));
    format!(
        r#"# Foyer Setup's shell
unset HISTFILE HISTCONTROL HISTIGNORE PROMPT_COMMAND
HISTSIZE=10000
INPUTRC=/dev/null
set -o history
set +H
PS1='\[\e[1;97m\]$ '
PS0='\e[0m'
bind '"\e[99~": redraw-current-line'
__foyer_report() {{
    local code=$? entry number line
    entry=$(HISTTIMEFORMAT= builtin history 1)
    entry=${{entry#"${{entry%%[![:space:]]*}}"}}
    number=${{entry%%[!0-9]*}}
    line=${{entry#"$number"}}
    line=${{line#\*}}
    line=${{line#"${{line%%[![:space:]]*}}"}}
    builtin printf '\e[0m'
    builtin printf '%s\t%s\t%s\0' "${{number:-0}}" "$code" "${{line:0:{LINE_KEPT}}}" >>{fifo}
}}
PROMPT_COMMAND=__foyer_report
( (
    at=0
    while [ -d "$(dirname {hold})" ]; do
        if [ ! -e {hold} ]; then at=0
        elif (( at++ % 25 == 0 )); then sudo -n -v
        fi
        sleep 2
    done
) </dev/null >/dev/null 2>&1 &)
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(number: u64, code: i32, line: &str) -> Report {
        Report {
            number,
            code,
            line: line.into(),
        }
    }

    #[test]
    fn reports_come_out_whole() {
        let mut s = Splitter::default();
        assert!(s.push(b"1\t0\t").is_empty());
        assert_eq!(
            s.push(b"\x002\t3\t(exit 3)\x00junk\x00"),
            [report(1, 0, ""), report(2, 3, "(exit 3)")]
        );
    }

    #[test]
    fn own_and_typed_lines_are_told_apart() {
        let mut last = None;
        assert_eq!(
            classify(&report(0, 0, ""), &mut last, Some("ls")),
            Kind::Ready
        );
        assert_eq!(
            classify(&report(0, 130, ""), &mut last, Some("ls")),
            Kind::Nothing
        );
        assert_eq!(
            classify(&report(1, 0, "echo hi"), &mut last, Some("ls")),
            Kind::Users(0)
        );
        assert_eq!(
            classify(&report(2, 3, "ls"), &mut last, Some("ls")),
            Kind::Ours(3)
        );
        assert_eq!(
            classify(&report(3, 0, "ls"), &mut last, None),
            Kind::Users(0)
        );
    }

    #[test]
    fn a_long_line_still_matches() {
        let long = "x".repeat(LINE_KEPT + 50);
        let mut last = Some(1);
        let got = classify(&report(2, 0, &long[..LINE_KEPT]), &mut last, Some(&long));
        assert_eq!(got, Kind::Ours(0));
    }

    #[test]
    fn quoting_survives_quotes() {
        assert_eq!(quote("a b"), "'a b'");
        assert_eq!(quote("it's"), r"'it'\''s'");
        assert!(rcfile("/run/x y/fifo", "/h").contains(">>'/run/x y/fifo'"));
    }

    #[test]
    fn a_real_bash_reports_codes_and_lines() {
        use std::io::Write;
        let dir = tempfile::tempdir().unwrap();
        let fifo = dir.path().join("out");
        std::fs::write(
            dir.path().join("rc"),
            rcfile(fifo.to_str().unwrap(), "/nowhere/hold"),
        )
        .unwrap();
        let mut bash = std::process::Command::new("bash")
            .args(["--noprofile", "--rcfile"])
            .arg(dir.path().join("rc"))
            .arg("-i")
            .env("HOME", dir.path())
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let stdin = bash.stdin.as_mut().unwrap();
        stdin
            .write_all(b"true\n(exit 3)\n(exit 3)\n\necho 'a b'\n")
            .unwrap();
        drop(bash.stdin.take());
        bash.wait().unwrap();
        let got = Splitter::default().push(&std::fs::read(&fifo).unwrap());
        let mut last = None;
        let kinds: Vec<Kind> = got
            .iter()
            .map(|r| classify(r, &mut last, Some("(exit 3)")))
            .collect();
        assert_eq!(
            kinds,
            [
                Kind::Ready,
                Kind::Users(0),
                Kind::Ours(3),
                Kind::Ours(3),
                Kind::Nothing,
                Kind::Users(0)
            ]
        );
    }
}
