//! The text scanners over `.slint` sources: the `from ".."` imports, the `Nav.zone` writes and
//! `zone:` bindings, the asset literals, the `export` aliases and the `global` declarations. They
//! search text (comments and strings skipped as tokens) and know nothing of the compiler.

use super::*;

/// The relative paths of the `from "..."` imports in a .slint text (comments skipped).
pub(crate) fn scan_import_paths(text: &str) -> Vec<String> {
    let mut clean = String::with_capacity(text.len());
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        if c == '/' && it.peek() == Some(&'/') {
            for d in it.by_ref() {
                if d == '\n' {
                    clean.push('\n');
                    break;
                }
            }
        } else if c == '/' && it.peek() == Some(&'*') {
            it.next();
            let mut prev = ' ';
            for d in it.by_ref() {
                if prev == '*' && d == '/' {
                    break;
                }
                prev = d;
            }
            clean.push(' ');
        } else {
            clean.push(c);
        }
    }
    let mut out = vec![];
    let mut rest = clean.as_str();
    while let Some(i) = rest.find("from") {
        let after = rest[i + 4..].trim_start();
        if let Some(q) = after.strip_prefix('"')
            && let Some(end) = q.find('"')
        {
            out.push(q[..end].to_string());
        }
        rest = &rest[i + 4..];
    }
    out
}

/// Every `Nav.zone = <expr>;` in a `.slint` text (a text search, spec 7.1: comments and string
/// contents do not count; `==` is a comparison, not a write): the byte offset of `Nav` and the
/// string literals of the right-hand side (none for `Nav.zone = root.zone;`).
pub fn scan_zone_writes(text: &str) -> Vec<(usize, Vec<String>)> {
    scan_zone_assign(text, "Nav.zone", b'=')
}

/// 1.9: every `zone: <expr>;` binding in a `.slint` text, the way a theme sets the `zone` of the
/// `Page` component of `@lco` (whose handler writes `Nav.zone`): the byte offset of `zone` and the
/// string literals of the expression. `out property <string> zone-name: ...` and `root.zone` reads
/// are not bindings of `zone`.
///
/// A `zone` that is not the `Page`'s is not one: the declaration of a property of that name, and a
/// binding inside an element of a component the theme declares with a `zone` property of its own
/// ([`zone_owners`]; this text's own components here, [`scan_zone_bindings_skipping`] for more).
pub fn scan_zone_bindings(text: &str) -> Vec<(usize, Vec<String>)> {
    scan_zone_bindings_skipping(text, &zone_owners(text))
}

/// [`scan_zone_bindings`] without the bindings inside elements named in `owners`.
pub fn scan_zone_bindings_skipping(
    text: &str,
    owners: &std::collections::BTreeSet<String>,
) -> Vec<(usize, Vec<String>)> {
    let t = blank_trivia(text);
    scan_zone_assign(text, "zone", b':')
        .into_iter()
        .filter(|(at, _)| {
            !is_property_decl(&t, *at)
                && !enclosing_element(&t, *at).is_some_and(|e| owners.contains(e))
        })
        .collect()
}

/// The components a text declares with a property named `zone` (`in property <string> zone`):
/// a binding `zone:` on one of them sets that property, never `Nav.zone`.
pub fn zone_owners(text: &str) -> std::collections::BTreeSet<String> {
    let t = blank_trivia(text);
    let b = t.as_bytes();
    let is_id = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c == b'-' || c == b'.';
    let mut out = std::collections::BTreeSet::new();
    let mut from = 0;
    while let Some(p) = t[from..].find("zone") {
        let at = from + p;
        from = at + 4;
        if at > 0 && is_id(b[at - 1]) || b.get(from).is_some_and(|c| is_id(*c)) {
            continue;
        }
        if !is_property_decl(&t, at) {
            continue;
        }
        // the header of the block it is in: `component Dock inherits Rectangle`
        if let Some(h) = block_header(&t, at)
            && let Some(rest) = h
                .rsplit("component")
                .next()
                .filter(|_| h.contains("component"))
            && let Some(name) = rest.split_whitespace().next()
        {
            out.insert(name.to_string());
        }
    }
    out
}

/// Whether the name at `at` is declared as a property: `property <T> name`.
fn is_property_decl(t: &str, at: usize) -> bool {
    t[..at]
        .trim_end()
        .strip_suffix('>')
        .and_then(|p| p.rfind('<').map(|lt| &p[..lt]))
        .is_some_and(|before| before.trim_end().ends_with("property"))
}

/// The text before the `{` of the innermost block that holds `at` (up to the previous `;`, `{` or
/// `}`), trimmed.
fn block_header(t: &str, at: usize) -> Option<&str> {
    let b = t.as_bytes();
    let mut depth = 0usize;
    let mut i = at;
    while i > 0 {
        i -= 1;
        match b[i] {
            b'}' => depth += 1,
            b'{' if depth == 0 => {
                let start = t[..i].rfind([';', '{', '}']).map_or(0, |p| p + 1);
                return Some(t[start..i].trim());
            }
            b'{' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// The element type the binding at `at` is written in: `Dock` of `Dock { zone: "x"; }` and of
/// `d := Dock { ... }`, `Page` of `component Mine inherits Page { zone: "x"; }`.
fn enclosing_element(t: &str, at: usize) -> Option<&str> {
    let h = block_header(t, at)?;
    let h = h.rsplit([':', '>']).next().unwrap_or(h).trim();
    h.rsplit(|c: char| c.is_whitespace())
        .next()
        .filter(|w| !w.is_empty())
}

/// The shared scan of [`scan_zone_writes`] and [`scan_zone_bindings`]: `word`, then `op` (and not
/// `op` twice), then the expression up to `;` or `}`.
fn scan_zone_assign(text: &str, word: &str, op: u8) -> Vec<(usize, Vec<String>)> {
    let t = blank_trivia(text);
    let b = t.as_bytes();
    let is_id = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c == b'-' || c == b'.';
    let mut out = vec![];
    let mut from = 0;
    while let Some(p) = t[from..].find(word) {
        let at = from + p;
        from = at + word.len();
        if at > 0 && is_id(b[at - 1]) || b.get(from).is_some_and(|c| is_id(*c)) {
            continue;
        }
        let mut j = from;
        while j < b.len() && (b[j] == b' ' || b[j] == b'\t' || b[j] == b'\n' || b[j] == b'\r') {
            j += 1;
        }
        if b.get(j) != Some(&op) || b.get(j + 1) == Some(&op) {
            continue;
        }
        let end = t[j..].find([';', '}']).map(|e| j + e).unwrap_or(b.len());
        let mut names = vec![];
        let mut k = j + 1;
        while let Some(q) = t[k..end].find('"') {
            let open = k + q;
            let Some(c) = t[open + 1..end].find('"') else {
                break;
            };
            let close = open + 1 + c;
            // an operand of a comparison inside the value (`m == "rules" ? ... : ...`) is not a zone
            let before = t[j + 1..open].trim_end();
            let after = t[close + 1..end].trim_start();
            let compared = ["==", "!="]
                .iter()
                .any(|op| before.ends_with(op) || after.starts_with(op));
            if !compared && !in_call_args(&t[j + 1..open]) {
                names.push(text[open + 1..close].to_string());
            }
            k = close + 1;
        }
        out.push((at, names));
    }
    out
}

/// Whether the text before a string literal leaves it inside the arguments of a call
/// (`Params.flag("show-keys") ? ...`: the nearest unclosed `(` follows a name), not inside a plain
/// group (`(a > 0 ? "list" : "rows")`).
fn in_call_args(before: &str) -> bool {
    let mut stack: Vec<bool> = vec![];
    let mut prev = ' ';
    for c in before.chars() {
        match c {
            '(' => stack.push(prev.is_ascii_alphanumeric() || prev == '_' || prev == '-'),
            ')' => {
                stack.pop();
            }
            _ => {}
        }
        if !c.is_whitespace() {
            prev = c;
        }
    }
    stack.last().copied().unwrap_or(false)
}

pub(crate) fn scan_slint_files(dir: &Path, out: &mut Vec<PathBuf>, depth: usize, n: &mut usize) {
    if depth > MAX_WALK_DEPTH {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        *n += 1;
        if *n > MAX_WALK_FILES {
            return;
        }
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        let p = e.path();
        if ft.is_dir() {
            scan_slint_files(&p, out, depth + 1, n);
        } else if p.extension().is_some_and(|x| x == "slint") {
            out.push(p);
        }
    }
}

/// Every `@image-url("..")` and bare `import "font";` literal in a .slint text, as
/// (offset of the literal, literal, is_font). A real scan: comments and ordinary strings are
/// skipped as tokens (a `//` inside a string does not start a comment, a keyword inside a
/// comment or string is not a reference), and whitespace is allowed before the `(`.
pub fn scan_asset_refs(text: &str) -> Vec<(usize, String, bool)> {
    let b = text.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    // read a string literal starting at the quote at `q`, unescaped with Slint's rules (`\"`,
    // `\\`, `\n`, `\u{..}`; a `\{..}` template is skipped whole and makes the literal unreadable);
    // returns (content, index after the closing quote)
    let read_str = |q: usize| -> (String, usize) {
        let mut j = q + 1;
        let mut lit: Vec<u8> = Vec::new();
        while j < b.len() && b[j] != b'"' {
            if b[j] != b'\\' || j + 1 >= b.len() {
                lit.push(b[j]);
                j += 1;
                continue;
            }
            j += 1;
            match b[j] {
                b'n' => lit.push(b'\n'),
                b't' => lit.push(b'\t'),
                b'r' => lit.push(b'\r'),
                b'u' if b.get(j + 1) == Some(&b'{') => {
                    let end = text[j..].find('}').map(|e| j + e).unwrap_or(b.len());
                    let hex = text.get(j + 2..end).unwrap_or("");
                    match u32::from_str_radix(hex.trim(), 16)
                        .ok()
                        .and_then(char::from_u32)
                    {
                        Some(c) => lit.extend_from_slice(c.to_string().as_bytes()),
                        None => lit.push(b'?'),
                    }
                    j = end;
                }
                b'{' => {
                    // string template: skip to the matching brace (strings inside it may hold
                    // braces and templates of their own), the value is not a literal
                    j = skip_template(b, j + 1);
                    lit.push(0xff);
                    continue;
                }
                c => lit.push(c),
            }
            j += 1;
        }
        (
            String::from_utf8_lossy(&lit).to_string(),
            (j + 1).min(b.len()),
        )
    };
    // end of a block comment starting at `i`; they nest, as in Slint
    let block_end = |i: usize| -> usize {
        let (mut j, mut depth) = (i, 0);
        while j < b.len() {
            if b[j..].starts_with(b"/*") {
                depth += 1;
                j += 2;
            } else if b[j..].starts_with(b"*/") {
                depth -= 1;
                j += 2;
                if depth == 0 {
                    return j;
                }
            } else {
                j += 1;
            }
        }
        b.len()
    };
    let skip_ws = |mut j: usize| -> usize {
        loop {
            while j < b.len() && b[j].is_ascii_whitespace() {
                j += 1;
            }
            if j < b.len() && b[j..].starts_with(b"/*") {
                j = block_end(j);
            } else if j < b.len() && b[j..].starts_with(b"//") {
                j = text[j..].find('\n').map(|e| j + e).unwrap_or(b.len());
            } else {
                return j;
            }
        }
    };
    while i < b.len() {
        match b[i] {
            b'/' if b.get(i + 1) == Some(&b'/') => {
                i = text[i..].find('\n').map(|e| i + e).unwrap_or(b.len());
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                i = block_end(i);
            }
            b'"' => {
                i = read_str(i).1;
            }
            b'@' => {
                // Slint reads `@ image-url` and `@image_url` as the same thing (trivia after the
                // `@` is allowed and `_` equals `-` in identifiers; r22-VL-2)
                let n0 = skip_ws(i + 1);
                let mut n1 = n0;
                while n1 < b.len()
                    && (b[n1].is_ascii_alphanumeric() || b[n1] == b'_' || b[n1] == b'-')
                {
                    n1 += 1;
                }
                if text[n0..n1].replace('_', "-") != "image-url" {
                    i += 1;
                    continue;
                }
                let j = skip_ws(n1);
                if b.get(j) == Some(&b'(') {
                    let k = skip_ws(j + 1);
                    if b.get(k) == Some(&b'"') {
                        let (lit, next) = read_str(k);
                        out.push((k + 1, lit, false));
                        i = next;
                        continue;
                    }
                }
                i += 1;
            }
            c if (c.is_ascii_alphabetic() || c == b'_')
                && text[i..].starts_with("import")
                && (i == 0
                    || !(b[i - 1].is_ascii_alphanumeric()
                        || b[i - 1] == b'_'
                        || b[i - 1] == b'-')) =>
            {
                let j = skip_ws(i + "import".len());
                if b.get(j) == Some(&b'"') {
                    let (lit, next) = read_str(j);
                    let after = skip_ws(next);
                    if b.get(after) == Some(&b';') {
                        out.push((j + 1, lit, true));
                    }
                    i = next;
                } else {
                    i += "import".len();
                }
            }
            c if c.is_ascii_alphanumeric() || c == b'_' || c == b'-' => {
                // skip a whole identifier so `reimport` or `my-import` never matches
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_' || b[i] == b'-')
                {
                    i += 1;
                }
            }
            _ => i += 1,
        }
    }
    out
}

/// Index after the `}` that closes a string template whose `\{` ended just before `j`. Strings
/// inside the template are skipped whole, as Slint's lexer does (r22-VL-3).
pub(super) fn skip_template(b: &[u8], mut j: usize) -> usize {
    let mut depth = 1;
    while j < b.len() && depth > 0 {
        match b[j] {
            b'{' => depth += 1,
            b'}' => depth -= 1,
            b'"' => {
                j = skip_string(b, j);
                continue;
            }
            _ => {}
        }
        j += 1;
    }
    j
}

/// Index after the string literal whose opening quote is at `q`.
fn skip_string(b: &[u8], q: usize) -> usize {
    let mut j = q + 1;
    while j < b.len() && b[j] != b'"' {
        if b[j] == b'\\' && b.get(j + 1) == Some(&b'{') {
            j = skip_template(b, j + 2);
        } else {
            j += if b[j] == b'\\' { 2 } else { 1 };
        }
    }
    (j + 1).min(b.len())
}

/// The text with comments and string contents blanked to spaces (same length, same offsets).
pub(crate) fn blank_trivia(text: &str) -> String {
    let b = text.as_bytes();
    let mut v = b.to_vec();
    let blank = |v: &mut Vec<u8>, from: usize, to: usize| {
        for c in &mut v[from..to.min(b.len())] {
            if *c != b'\n' {
                *c = b' ';
            }
        }
    };
    let mut i = 0;
    while i < b.len() {
        if b[i..].starts_with(b"//") {
            let e = text[i..].find('\n').map(|e| i + e).unwrap_or(b.len());
            blank(&mut v, i, e);
            i = e;
        } else if b[i..].starts_with(b"/*") {
            let (mut j, mut depth) = (i, 0);
            while j < b.len() {
                if b[j..].starts_with(b"/*") {
                    depth += 1;
                    j += 2;
                } else if b[j..].starts_with(b"*/") {
                    depth -= 1;
                    j += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    j += 1;
                }
            }
            blank(&mut v, i, j);
            i = j;
        } else if b[i] == b'"' {
            let e = skip_string(b, i);
            blank(&mut v, i + 1, e.saturating_sub(1).max(i + 1));
            i = e;
        } else {
            i += 1;
        }
    }
    String::from_utf8(v).unwrap_or_default()
}

/// `export { A as Name }` clauses that give `Name` to something, with the offset of the name,
/// unless the clause re-exports from the shipped `@lco/api.slint` (r22-VL-5).
pub fn scan_export_aliases(text: &str) -> Vec<(usize, String)> {
    let t = blank_trivia(text);
    let b = t.as_bytes();
    let is_id = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c == b'-';
    let mut out = vec![];
    let mut i = 0;
    while let Some(p) = t[i..].find("export") {
        let st = i + p;
        i = st + 6;
        if st > 0 && is_id(b[st - 1]) || b.get(i).is_some_and(|c| is_id(*c)) {
            continue;
        }
        let mut j = i;
        while j < b.len() && b[j].is_ascii_whitespace() {
            j += 1;
        }
        if b.get(j) != Some(&b'{') {
            continue;
        }
        let Some(close) = t[j..].find('}').map(|e| j + e) else {
            continue;
        };
        // `from "..."` after the brace: the literal is read from the original text
        let mut k = close + 1;
        while k < b.len() && b[k].is_ascii_whitespace() {
            k += 1;
        }
        let from_api = t[k..].starts_with("from") && {
            let mut q = k + 4;
            while q < b.len() && b[q].is_ascii_whitespace() {
                q += 1;
            }
            b.get(q) == Some(&b'"')
                && text[q + 1..]
                    .split('"')
                    .next()
                    .is_some_and(|l| l.starts_with("@lco/") && l.ends_with("api.slint"))
        };
        if !from_api {
            let mut off = j + 1;
            for item in t[j + 1..close].split(',') {
                let words: Vec<&str> = item.split_whitespace().collect();
                if words.len() == 3
                    && words[1] == "as"
                    && let Some(rel) = item.find(words[2])
                {
                    out.push((off + rel, words[2].replace('_', "-")));
                }
                off += item.len() + 1;
            }
        }
        i = close;
    }
    out
}

/// Names of the `global Name` declarations in a .slint text, with the offset of the name
/// (comments, nested ones too, and strings are skipped).
pub fn scan_global_decls(text: &str) -> Vec<(usize, String)> {
    let b = text.as_bytes();
    let is_id = |c: u8| c.is_ascii_alphanumeric() || c == b'_' || c == b'-';
    let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        if b[i..].starts_with(b"//") {
            i = text[i..].find('\n').map(|e| i + e).unwrap_or(b.len());
        } else if b[i..].starts_with(b"/*") {
            let mut depth = 0;
            while i < b.len() {
                if b[i..].starts_with(b"/*") {
                    depth += 1;
                    i += 2;
                } else if b[i..].starts_with(b"*/") {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    i += 1;
                }
            }
        } else if b[i] == b'"' {
            i = skip_string(b, i);
        } else if is_id(b[i]) {
            let st = i;
            while i < b.len() && is_id(b[i]) {
                i += 1;
            }
            if &text[st..i] == "global" {
                let mut j = i;
                while j < b.len() && b[j].is_ascii_whitespace() {
                    j += 1;
                }
                let ns = j;
                while j < b.len() && is_id(b[j]) {
                    j += 1;
                }
                if j > ns && j > i {
                    out.push((ns, text[ns..j].to_string()));
                }
            }
        } else {
            i += 1;
        }
    }
    out
}
