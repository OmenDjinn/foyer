//! The texts of the pages, as plain lines. SPDX-License-Identifier: GPL-3.0-only

/// The characters a name stands for, whatever its marks and spaces: two names that agree are one game's.
pub fn plain(name: &str) -> String {
    name.chars()
        .filter(|c| !matches!(c, '™' | '®' | '©'))
        .flat_map(char::to_lowercase)
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// What an edition is called, at the end of a name. "Ultimate" alone is no edition: some games are called so.
const EDITIONS: [&str; 18] = [
    "game of the year edition",
    "goty edition",
    "goty",
    "definitive edition",
    "complete edition",
    "deluxe edition",
    "gold edition",
    "ultimate edition",
    "enhanced edition",
    "special edition",
    "standard edition",
    "anniversary edition",
    "director's cut",
    "director’s cut",
    "season update",
    "remastered",
    "remaster",
    "hd",
];

/// The name of the game itself, without its marks and without the words for an edition of it.
pub fn short_name(name: &str) -> String {
    let mut t: String = name
        .chars()
        .filter(|c| !matches!(c, '™' | '®' | '©'))
        .collect();
    loop {
        let s = t.trim_end().trim_end_matches([')', ']']);
        let low = s.to_ascii_lowercase();
        let cut = EDITIONS.iter().find_map(|e| {
            let rest = &s[..low.strip_suffix(e)?.len()];
            let left = rest.trim_end_matches(|c: char| !c.is_alphanumeric());
            (left.len() < rest.len() && !left.is_empty()).then(|| left.to_string())
        });
        match cut {
            Some(c) => t = c,
            None => return t.trim().to_string(),
        }
    }
}

/// `&#145;` and its like: old pages number these signs as Windows does, and browsers follow them.
const WINDOWS: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}',
    '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
];

fn entity(e: &str) -> Option<char> {
    Some(match e {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        "ndash" => '–',
        "mdash" => '—',
        "hellip" => '…',
        "rsquo" => '’',
        "lsquo" => '‘',
        "rdquo" => '”',
        "ldquo" => '“',
        "bull" => '•',
        "trade" => '™',
        "reg" => '®',
        "copy" => '©',
        "eacute" => 'é',
        _ => {
            let n = e.strip_prefix('#')?;
            let n = match n.strip_prefix(['x', 'X']) {
                Some(h) => u32::from_str_radix(h, 16).ok()?,
                None => n.parse().ok()?,
            };
            let c = match n {
                0x80..=0x9f => WINDOWS[n as usize - 0x80],
                _ => char::from_u32(n)?,
            };
            Some(c).filter(|c| !c.is_control())?
        }
    })
}

pub fn unescape(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    let mut rest = t;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let tail = &rest[i + 1..];
        match tail
            .find(';')
            .filter(|n| *n <= 8)
            .and_then(|n| entity(&tail[..n]).map(|c| (n, c)))
        {
            Some((n, c)) => {
                out.push(c);
                rest = &tail[n + 1..];
            }
            None => {
                out.push('&');
                rest = tail;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Tags are taken out; those that begin a line do so.
fn untag(t: &str, open: char, close: char) -> String {
    let mut out = String::with_capacity(t.len());
    let mut rest = t;
    while let Some(i) = rest.find(open) {
        out.push_str(&rest[..i]);
        let tail = &rest[i + open.len_utf8()..];
        let Some(n) = tail.find(close).filter(|n| *n <= 1200) else {
            out.push(open);
            rest = tail;
            continue;
        };
        let tag = tail[..n].trim().to_lowercase();
        let name: String = tag
            .trim_start_matches('/')
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '*')
            .collect();
        // "[1.17]" and "<3" are text
        let is_tag = matches!(
            name.as_str(),
            "b" | "i"
                | "u"
                | "s"
                | "strike"
                | "h1"
                | "h2"
                | "h3"
                | "h4"
                | "h5"
                | "p"
                | "br"
                | "hr"
                | "a"
                | "url"
                | "img"
                | "video"
                | "previewyoutube"
                | "list"
                | "olist"
                | "ul"
                | "ol"
                | "li"
                | "*"
                | "quote"
                | "code"
                | "spoiler"
                | "noparse"
                | "table"
                | "tr"
                | "th"
                | "td"
                | "strong"
                | "em"
                | "span"
                | "div"
                | "figure"
                | "figcaption"
                | "iframe"
                | "carousel"
                | "center"
                | "blockquote"
                | "c"
                | "dynamiclink"
                | "expand"
        );
        if !is_tag {
            out.push(open);
            rest = tail;
            continue;
        }
        let end = tag.starts_with('/');
        match name.as_str() {
            "br" => out.push('\n'),
            "*" | "li" if !end => out.push_str("\n• "),
            "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "div" | "quote" | "blockquote" | "tr"
            | "list" | "olist" | "ul" | "ol" | "hr" | "table" | "figure" => out.push('\n'),
            "td" | "th" if end => out.push(' '),
            _ => {}
        }
        rest = &tail[n + close.len_utf8()..];
        // what stands between these is no text
        if !end && matches!(name.as_str(), "img" | "video" | "previewyoutube" | "iframe") {
            let stop = format!("{open}/{name}{close}");
            let low = rest.to_ascii_lowercase();
            if let Some(i) = low.find(&stop).filter(|i| *i <= 2000) {
                rest = &rest[i + stop.len()..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// BBCode and HTML as plain lines: no more than one empty one in a row, and not longer than that many characters.
pub fn lines(t: &str, most: usize) -> String {
    let t = t.replace("\r\n", "\n").replace('\r', "\n");
    let t = unescape(&untag(&untag(&t, '[', ']'), '<', '>'));
    let mut out = String::new();
    let mut empty = true;
    for l in t.lines() {
        let l: Vec<&str> = l
            .split_whitespace()
            .filter(|w| !w.contains("{STEAM_CLAN") && !w.contains("{STEAM_APP"))
            .collect();
        let l: String = l
            .join(" ")
            .chars()
            .filter(|c| !c.is_control() && !matches!(*c as u32, 0xfe0e | 0xfe0f | 0x200b..=0x200f | 0x202a..=0x202e | 0x2066..=0x2069 | 0x1f000..=0x1faff))
            .collect();
        let l = l.trim();
        if l.is_empty() || l == "•" {
            if !empty {
                out.push('\n');
            }
            empty = true;
            continue;
        }
        out.push_str(l);
        out.push('\n');
        empty = false;
    }
    cut(out.trim(), most)
}

/// One line of it.
pub fn line(t: &str, most: usize) -> String {
    cut(
        &lines(t, usize::MAX)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" "),
        most,
    )
}

fn cut(t: &str, most: usize) -> String {
    if t.chars().count() <= most {
        return t.to_string();
    }
    let s: String = t.chars().take(most.saturating_sub(1)).collect();
    let end = s
        .rfind(|c: char| c.is_whitespace())
        .filter(|i| *i > s.len() / 2)
        .unwrap_or(s.len());
    format!("{}…", s[..end].trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_agree_without_their_marks() {
        assert_eq!(
            plain("The Last of Us™ Part II Remastered"),
            plain("The Last of Us Part II: Remastered")
        );
        assert_eq!(
            plain("DRAGON BALL: Sparking! ZERO"),
            plain("Dragon Ball Sparking Zero")
        );
        assert_ne!(plain("Portal"), plain("Portal 2"));
    }
    #[test]
    fn an_edition_is_of_the_same_game() {
        for (a, b) in [
            (
                "The Last of Us™ Part II Remastered",
                "The Last of Us Part II",
            ),
            ("eFootball PES 2021 SEASON UPDATE", "eFootball PES 2021"),
            ("Super Smash Bros. Ultimate", "Super Smash Bros. Ultimate"),
            ("Thing: Definitive Edition (GOTY)", "Thing"),
            ("Remastered", "Remastered"),
            ("Éclat HD", "Éclat"),
        ] {
            assert_eq!(short_name(a), b);
        }
    }
    #[test]
    fn markup_becomes_lines() {
        let t = "[h3]Always [b][url=https://a.b/c]new[/url][/b]. He is\n\n\n[img]{STEAM_CLAN_IMAGE}/1/a.jpg[/img]\n[list][*]One[*]Two &amp; three[/list]\n[1.17] stays, so does <3";
        assert_eq!(
            lines(t, 500),
            "Always new. He is\n\n• One\n• Two & three\n\n[1.17] stays, so does <3"
        );
        assert_eq!(
            line("<img src=\"x\"/><br/><p>Once&nbsp;more</p>", 100),
            "Once more"
        );
        assert_eq!(line("one two three four", 10), "one two…");
        assert_eq!(unescape("a & b &#39;c&#x27; &nope;"), "a & b 'c' &nope;");
        assert_eq!(
            unescape("&#145;One&#146; &#x97; &#133;&#128;&#159;&#129;"),
            "‘One’ — …€Ÿ&#129;"
        );
    }
    #[test]
    fn an_open_tag_at_the_end_is_no_trap() {
        assert_eq!(lines("[img]https://a/b.png", 100), "https://a/b.png");
        assert_eq!(lines("[", 100), "[");
        assert_eq!(lines("é[b", 100), "é[b");
    }
}
