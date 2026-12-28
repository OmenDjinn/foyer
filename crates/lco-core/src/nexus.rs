//! Nexus Mods words (Theme API 1.31): the Browse tabs and what each asks for, counts, sizes and dates in words, the site's
//! markup turned into plain text, the site's addresses. Pure functions; the requests are in lco-media's `nexus`, the pages
//! in the NXE host.

/// The Browse tabs, in order.
pub const TABS: [&str; 5] = ["Trending", "Latest", "Updated", "Endorsed", "Search"];

/// Where the key for the site is kept: the keyring namespace and key name (`lco_ext::secrets::SecretStore`).
pub const KEY_NS: &str = "nexus";
/// The key's name in the keyring.
pub const KEY_NAME: &str = "api-key";

/// A Browse tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    /// Nexus' own trending list (the site's choice; no sort)
    Trending,
    /// newest first
    Latest,
    /// last updated first
    Updated,
    /// most endorsed first
    Endorsed,
    /// what was typed, most downloaded first
    Search,
}

impl Tab {
    /// The tab at a tab index; Trending for one out of range.
    pub fn at(i: i32) -> Tab {
        match i {
            1 => Tab::Latest,
            2 => Tab::Updated,
            3 => Tab::Endorsed,
            4 => Tab::Search,
            _ => Tab::Trending,
        }
    }
    /// Its index in [`TABS`].
    pub fn index(self) -> i32 {
        match self {
            Tab::Trending => 0,
            Tab::Latest => 1,
            Tab::Updated => 2,
            Tab::Endorsed => 3,
            Tab::Search => 4,
        }
    }
    /// The search's sort field and direction for this tab; None for Trending (its own list).
    pub fn sort(self) -> Option<(&'static str, &'static str)> {
        match self {
            Tab::Trending => None,
            Tab::Latest => Some(("new", "desc")),
            Tab::Updated => Some(("updated", "desc")),
            Tab::Endorsed => Some(("endorsements", "desc")),
            Tab::Search => Some(("downloads", "desc")),
        }
    }
    /// The order in words ("Newest first"); "" for Trending.
    pub fn sort_text(self) -> &'static str {
        match self {
            Tab::Trending => "",
            Tab::Latest => "Newest first",
            Tab::Updated => "Last updated first",
            Tab::Endorsed => "Most endorsed first",
            Tab::Search => "Most downloaded first",
        }
    }
    /// What the right-hand words of a row in this tab show.
    pub fn side(self, m: &ModWords) -> String {
        match self {
            Tab::Latest => m.created.clone(),
            Tab::Updated => m.updated.clone(),
            Tab::Endorsed => format!("{} endorsements", count_text(m.endorsements)),
            Tab::Trending | Tab::Search => {
                if m.downloads > 0 {
                    format!("{} downloads", count_text(m.downloads))
                } else {
                    String::new()
                }
            }
        }
    }
}

/// The figures of a mod that the words are made from.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModWords {
    /// endorsements
    pub endorsements: u64,
    /// downloads
    pub downloads: u64,
    /// "new 2 hours ago" ("" when not known)
    pub created: String,
    /// "updated 5 days ago" ("" when not known)
    pub updated: String,
}

/// A count in few characters: "254", "1.2k", "254k", "1.2M", "21M".
pub fn count_text(n: u64) -> String {
    fn one(n: u64, unit: u64, letter: char) -> String {
        let tenths = (n * 10 + unit / 2) / unit;
        if tenths < 100 {
            if tenths % 10 == 0 {
                format!("{}{letter}", tenths / 10)
            } else {
                format!("{}.{}{letter}", tenths / 10, tenths % 10)
            }
        } else {
            format!("{}{letter}", (n + unit / 2) / unit)
        }
    }
    // a value that rounds up to the next unit's 1 is said in that unit ("1M", not "1000k")
    if n >= 999_500_000 {
        one(n, 1_000_000_000, 'G')
    } else if n >= 999_500 {
        one(n, 1_000_000, 'M')
    } else if n >= 1_000 {
        one(n, 1_000, 'k')
    } else {
        n.to_string()
    }
}

/// "254k endorsements · 21M downloads" (a figure that is 0 is left out; "" when both are).
pub fn stats_text(endorsements: u64, downloads: u64) -> String {
    let mut parts = vec![];
    if endorsements > 0 {
        parts.push(format!("{} endorsements", count_text(endorsements)));
    }
    if downloads > 0 {
        parts.push(format!("{} downloads", count_text(downloads)));
    }
    parts.join(" \u{b7} ")
}

/// A size given in kilobytes, in words ("33 MB"); "" for 0.
pub fn kb_text(kb: u64) -> String {
    if kb == 0 {
        String::new()
    } else {
        crate::downloads::size_text(kb * 1024)
    }
}

/// A size in bytes, in words; "" for 0.
pub fn bytes_text(bytes: u64) -> String {
    if bytes == 0 {
        String::new()
    } else {
        crate::downloads::size_text(bytes)
    }
}

/// Days since 1970-01-01 of a civil date (Howard Hinnant's algorithm).
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The unix time of an ISO 8601 / RFC 3339 instant as the API writes them ("2026-12-17T01:52:28Z", with or without
/// fractions, "Z" or an offset); None for anything else.
pub fn parse_time(iso: &str) -> Option<i64> {
    let s = iso.trim();
    if s.len() < 19 {
        return None;
    }
    let b = s.as_bytes();
    let num = |a: usize, z: usize| -> Option<i64> {
        let t = s.get(a..z)?;
        if !t.bytes().all(|c| c.is_ascii_digit()) {
            return None;
        }
        t.parse().ok()
    };
    if b[4] != b'-'
        || b[7] != b'-'
        || (b[10] != b'T' && b[10] != b' ')
        || b[13] != b':'
        || b[16] != b':'
    {
        return None;
    }
    let (y, mo, d) = (num(0, 4)?, num(5, 7)? as u32, num(8, 10)? as u32);
    let (h, mi, sec) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || sec > 60 {
        return None;
    }
    // the rest: fractions, then Z or +hh:mm / -hh:mm (none = UTC)
    let mut rest = &s[19..];
    if let Some(r) = rest.strip_prefix('.') {
        let n = r.bytes().take_while(|c| c.is_ascii_digit()).count();
        rest = &r[n..];
    }
    let offset = match rest {
        "" | "Z" | "z" => 0,
        o if (o.starts_with('+') || o.starts_with('-')) && o.len() >= 3 => {
            let sign = if o.starts_with('-') { -1 } else { 1 };
            let oh: i64 = o.get(1..3)?.parse().ok()?;
            let om: i64 = match o.get(3..) {
                Some("") | None => 0,
                Some(t) => t.trim_start_matches(':').parse().ok()?,
            };
            sign * (oh * 3600 + om * 60)
        }
        _ => return None,
    };
    Some(days_from_civil(y, mo, d) * 86_400 + h * 3600 + mi * 60 + sec - offset)
}

/// How long ago, in words: "just now", "5 minutes ago", "2 hours ago", "yesterday", "5 days ago", "3 weeks ago",
/// "2 months ago", "a year ago", "3 years ago". A time in the future reads "just now".
pub fn ago_text(when: i64, now: i64) -> String {
    let d = (now - when).max(0);
    let (n, unit) = if d < 60 {
        return "just now".into();
    } else if d < 3600 {
        (d / 60, "minute")
    } else if d < 86_400 {
        (d / 3600, "hour")
    } else if d < 2 * 86_400 {
        return "yesterday".into();
    } else if d < 14 * 86_400 {
        (d / 86_400, "day")
    } else if d < 60 * 86_400 {
        (d / (7 * 86_400), "week")
    } else if d < 365 * 86_400 {
        (d / (30 * 86_400), "month")
    } else {
        (d / (365 * 86_400), "year")
    };
    match n {
        1 if unit == "year" => "a year ago".into(),
        1 => format!("1 {unit} ago"),
        _ => format!("{n} {unit}s ago"),
    }
}

/// "updated 5 days ago" from the API's time; "" when it does not parse.
pub fn when_text(verb: &str, iso: &str, now: i64) -> String {
    match parse_time(iso) {
        Some(t) => format!("{verb} {}", ago_text(t, now)),
        None => String::new(),
    }
}

/// The site's own BBCode tags (anything else in brackets is prose).
const BBCODE: [&str; 30] = [
    "*", "b", "i", "u", "s", "url", "img", "list", "quote", "spoiler", "center", "left", "right",
    "youtube", "table", "tr", "td", "th", "size", "color", "font", "code", "line", "hr", "heading",
    "sub", "sup", "align", "email", "ol",
];

/// Where `needle` (ASCII, lower case) starts in `hay`, case ignored.
fn find_ci(hay: &str, needle: &str) -> Option<usize> {
    let (h, n) = (hay.as_bytes(), needle.as_bytes());
    (0..h.len().saturating_sub(n.len()) + 1).find(|&i| h[i..i + n.len()].eq_ignore_ascii_case(n))
}

/// The site's markup (BBCode with some HTML) as plain words: tags go, links keep their words, lists get bullets, entities
/// are decoded, blank lines are collapsed to one.
pub fn plain_text(markup: &str) -> String {
    let mut out = String::with_capacity(markup.len());
    let mut rest = markup;
    while !rest.is_empty() {
        let next = rest.find(['[', '<', '&']).unwrap_or(rest.len());
        out.push_str(&rest[..next]);
        rest = &rest[next..];
        if rest.is_empty() {
            break;
        }
        match rest.as_bytes()[0] {
            b'[' => {
                let end = rest.find(']');
                let tag = end.map(|e| &rest[1..e]).unwrap_or("");
                let name = tag
                    .trim_start_matches('/')
                    .split(['=', ' '])
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                // "[bin/x64]" or "array[0]" is prose: only the site's own tags are tags
                let (Some(end), true) = (end, BBCODE.contains(&name.as_str())) else {
                    out.push('[');
                    rest = &rest[1..];
                    continue;
                };
                let closing = tag.starts_with('/');
                match name.as_str() {
                    "*" => out.push_str("\n\u{2022} "),
                    "list" | "quote" | "spoiler" | "center" | "left" | "right" | "youtube"
                    | "table" | "tr" => {
                        out.push('\n');
                    }
                    "img" if !closing => {
                        // the picture's address is not words: skip to its end (an unclosed tag: to the address's end)
                        rest = match find_ci(&rest[end..], "[/img]") {
                            Some(close) => &rest[end + close + 6..],
                            None => {
                                let after = &rest[end + 1..];
                                let stop = after
                                    .find(|c: char| c.is_whitespace() || c == '[' || c == '<')
                                    .unwrap_or(after.len());
                                &after[stop..]
                            }
                        };
                        continue;
                    }
                    "td" | "th" if closing => out.push(' '),
                    _ => {}
                }
                rest = &rest[end + 1..];
            }
            b'<' => {
                // "a < b" is prose: a tag starts with a letter or a slash and closes
                let looks = rest[1..]
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_alphabetic() || c == '/');
                let (Some(end), true) = (rest.find('>'), looks) else {
                    out.push('<');
                    rest = &rest[1..];
                    continue;
                };
                let tag = rest[1..end].trim().to_ascii_lowercase();
                let name: String = tag
                    .trim_start_matches('/')
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric())
                    .collect();
                let closing = tag.starts_with('/');
                match (name.as_str(), closing) {
                    ("br", _) | ("p", true) | ("div", true) | ("li", true) | ("tr", true) => {
                        out.push('\n')
                    }
                    ("li", false) => out.push_str("\n\u{2022} "),
                    ("td", true) | ("th", true) => out.push(' '),
                    _ => {}
                }
                rest = &rest[end + 1..];
            }
            _ => {
                // an entity
                let end = rest.find(';').filter(|&e| e <= 8);
                match end {
                    Some(e) => {
                        let ent = &rest[1..e];
                        let decoded = match ent {
                            "amp" => Some('&'),
                            "lt" => Some('<'),
                            "gt" => Some('>'),
                            "quot" => Some('"'),
                            "apos" | "#39" => Some('\''),
                            "nbsp" => Some(' '),
                            e if e.starts_with('#') => e[1..]
                                .parse::<u32>()
                                .ok()
                                .or_else(|| {
                                    e.strip_prefix("#x")
                                        .or_else(|| e.strip_prefix("#X"))
                                        .and_then(|h| u32::from_str_radix(h, 16).ok())
                                })
                                .and_then(char::from_u32),
                            _ => None,
                        };
                        match decoded {
                            Some(c) => out.push(c),
                            None => out.push_str(&rest[..=e]),
                        }
                        rest = &rest[e + 1..];
                    }
                    None => {
                        out.push('&');
                        rest = &rest[1..];
                    }
                }
            }
        }
    }
    // tidy: trailing spaces, at most one blank line in a row
    let mut lines: Vec<&str> = out.lines().map(str::trim_end).collect();
    while lines.first().is_some_and(|l| l.trim().is_empty()) {
        lines.remove(0);
    }
    while lines.last().is_some_and(|l| l.trim().is_empty()) {
        lines.pop();
    }
    let mut tidy = String::new();
    let mut blank = false;
    for l in lines {
        if l.trim().is_empty() {
            if !blank {
                tidy.push('\n');
            }
            blank = true;
        } else {
            if !tidy.is_empty() {
                tidy.push('\n');
            }
            tidy.push_str(l.trim_start());
            blank = false;
        }
    }
    tidy
}

/// The first `most` characters of plain words, cut at a word and ended with an ellipsis; the whole when it fits.
pub fn short(text: &str, most: usize) -> String {
    let one_line: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if one_line.chars().count() <= most {
        return one_line;
    }
    let cut: String = one_line.chars().take(most).collect();
    let at = cut.rfind(' ').unwrap_or(cut.len());
    format!(
        "{}\u{2026}",
        cut[..at].trim_end_matches([',', ';', ':', '.'])
    )
}

/// The head words of a file category ("main" -> "Main files"), and its order on the Files page.
pub fn category_words(category: &str) -> (&'static str, u8) {
    match category {
        "main" => ("Main files", 0),
        "update" => ("Updates", 1),
        "optional" => ("Optional files", 2),
        "miscellaneous" => ("Miscellaneous", 3),
        "old_version" => ("Old versions", 4),
        "archived" => ("Archived", 5),
        _ => ("Other files", 6),
    }
}

/// The word of a file category on one row ("Main", "Update", "Optional", "Old version", "Miscellaneous"); "" for an unknown one.
pub fn category_word(category: &str) -> &'static str {
    match category {
        "main" => "Main",
        "update" => "Update",
        "optional" => "Optional",
        "miscellaneous" => "Miscellaneous",
        "old_version" => "Old version",
        "archived" => "Archived",
        _ => "",
    }
}

/// The address of a mod's page on the site.
pub fn mod_url(domain: &str, game_id: &str) -> String {
    format!("https://www.nexusmods.com/{domain}/mods/{game_id}")
}

/// The address of a mod's Files tab with one file's download button in view, as mod managers open it for free members
/// (the button fires the `nxm://` link the console catches).
pub fn file_url(domain: &str, game_id: &str, file_id: &str) -> String {
    format!("https://www.nexusmods.com/{domain}/mods/{game_id}?tab=files&file_id={file_id}&nmm=1")
}

/// The name of a mod's page on the site from its address ("https://www.nexusmods.com/cyberpunk2077/mods/41617" ->
/// ("cyberpunk2077", "41617")).
pub fn ids_of_url(url: &str) -> Option<(String, String)> {
    let path = url.split("://").nth(1)?.split('?').next()?;
    let mut it = path.split('/').filter(|p| !p.is_empty());
    it.next()?; // the host
    let domain = it.next()?;
    if it.next()? != "mods" {
        return None;
    }
    let id = it.next()?;
    (!domain.is_empty() && id.bytes().all(|c| c.is_ascii_digit()) && !id.is_empty())
        .then(|| (domain.to_string(), id.to_string()))
}

/// Lower-case letters and digits only, for matching names ("Cyberpunk 2077™" -> "cyberpunk2077").
pub fn plain_name(name: &str) -> String {
    name.chars()
        .flat_map(char::to_lowercase)
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// A typed key looks like a Nexus API key (the long base64 text the site gives): Ok, or why not.
pub fn key_looks_right(key: &str) -> Result<(), &'static str> {
    let k = key.trim();
    if k.is_empty() {
        return Ok(());
    }
    if k.chars().count() < 20 {
        return Err("It is too short to be a Nexus API key.");
    }
    if !k
        .bytes()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'/' | b'=' | b'-' | b'_' | b'.'))
    {
        return Err("A key has only letters, digits and + / = - _ . in it.");
    }
    Ok(())
}

/// The account line: "Signed in as Alex · Premium" | "Signed in as Alex" | "No API key: browsing only" | the trouble.
pub fn account_line(name: Option<&str>, premium: bool, trouble: &str) -> String {
    match (name, trouble) {
        (_, t) if !t.is_empty() => t.to_string(),
        (Some(n), _) if premium => format!("Signed in as {n} \u{b7} Premium"),
        (Some(n), _) => format!("Signed in as {n}"),
        (None, _) => "No API key: browsing only".into(),
    }
}

#[cfg(test)]
#[path = "nexus_tests.rs"]
mod tests;

/// How long after a download of a mod the site lets the user endorse it: 15 minutes.
pub const ENDORSE_WAIT_S: i64 = 15 * 60;

/// An `nxm://` link as the site's "mod manager download" button fires it for a free member:
/// `nxm://<domain>/mods/<mod>/files/<file>?key=<key>&expires=<unix seconds>&user_id=<id>`. The key is the site's, made
/// for this user and file for a few hours; it goes to the API's download-link request and nowhere else.
#[derive(Clone, PartialEq, Eq)]
pub struct NxmLink {
    /// the game's domain name ("cyberpunk2077")
    pub domain: String,
    /// the mod's page number
    pub mod_id: String,
    /// the file's number (the file version's game-scoped id of the v3 API)
    pub file_id: String,
    /// the site's download key for this user and file
    pub key: String,
    /// when the key stops being valid, unix seconds
    pub expires: i64,
    /// the user the key was made for; "" when the link does not say
    pub user_id: String,
}

/// Reads an `nxm://` link; Err says what is wrong with it, in the console's words. Every part is checked before it
impl std::fmt::Debug for NxmLink {
    /// The key is never printed.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NxmLink")
            .field("domain", &self.domain)
            .field("mod_id", &self.mod_id)
            .field("file_id", &self.file_id)
            .field("key", &"<redacted>")
            .field("expires", &self.expires)
            .field("user_id", &self.user_id)
            .finish()
    }
}

/// can go into an address: the domain's letters, digits in the numbers, the key's letters.
pub fn parse_nxm(url: &str) -> Result<NxmLink, &'static str> {
    let rest = url
        .trim()
        .strip_prefix("nxm://")
        .or_else(|| url.trim().strip_prefix("NXM://"))
        .ok_or("This is not an nxm link.")?;
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    let [domain, mods, mod_id, files, file_id] = parts[..] else {
        return Err("The nxm link has no mod and file in it.");
    };
    if mods != "mods" || files != "files" {
        return Err("The nxm link has no mod and file in it.");
    }
    let domain = domain.to_ascii_lowercase();
    let word_ok = |d: &str| {
        !d.is_empty()
            && d.len() <= 64
            && d.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
    };
    let digits = |n: &str| !n.is_empty() && n.len() <= 24 && n.bytes().all(|b| b.is_ascii_digit());
    if !word_ok(&domain) || !digits(mod_id) || !digits(file_id) {
        return Err("The nxm link names the game or the file in a way the console does not read.");
    }
    let (mut key, mut expires, mut user_id) = (String::new(), String::new(), String::new());
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        match k {
            "key" => key = v.to_string(),
            "expires" => expires = v.to_string(),
            "user_id" => user_id = v.to_string(),
            _ => {}
        }
    }
    // the site's keys are letters, digits, - and _ (base64url); = + and % are allowed for a padded or encoded one
    let key_ok = (8..=256).contains(&key.len())
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'=' | b'+' | b'%'));
    if !key_ok {
        return Err("The nxm link carries no download key: press the site's button again.");
    }
    let expires: i64 = expires
        .parse()
        .map_err(|_| "The nxm link carries no expiry time: press the site's button again.")?;
    if !user_id.is_empty() && !digits(&user_id) {
        return Err("The nxm link names the user in a way the console does not read.");
    }
    Ok(NxmLink {
        domain,
        mod_id: mod_id.to_string(),
        file_id: file_id.to_string(),
        key,
        expires,
        user_id,
    })
}

/// The words of the endorse row for a mod: by the site's state of it ("Endorsed" | "Abstained" | "Undecided" | ""),
/// when the console saw its download finish (unix seconds; None: never here) and the time now.
pub fn endorse_words(status: &str, downloaded_at: Option<i64>, now: i64) -> String {
    if status == "Endorsed" {
        return "Endorsed".into();
    }
    if let Some(t) = downloaded_at {
        // a clock that went back cannot make the wait longer than the site's
        let left = (t + ENDORSE_WAIT_S - now).min(ENDORSE_WAIT_S);
        if left > 0 {
            let min = (left + 59) / 60;
            return format!("Endorse in {min} min");
        }
    }
    if status.is_empty() && downloaded_at.is_none() {
        return String::new();
    }
    "Endorse".into()
}
