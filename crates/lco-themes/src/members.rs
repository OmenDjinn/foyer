//! The member list of a theme API text (`themes/lco/api.slint`): every struct field, global property,
//! callback and function as one line (`field S.f: T`, `prop G.p: T`, `callback G.c(a) -> r`,
//! `pure-callback ...`, `fn ...`). The frozen lists `members-1.0.txt`, `members-1.1.txt` and
//! `members-1.2.txt` of the golden themes are in this form; a 1.x edit must keep every line of them.
//! Used by the golden-theme generator in `lco-ui` and by `theme_api13_golden`.

use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Member {
    /// struct, field, type
    Field(String, String, String),
    /// global, property, type
    Prop(String, String, String),
    /// global, callback, params, return type, pure
    Callback(String, String, Vec<String>, String, bool),
    /// global, function, params, return type
    Func(String, String, Vec<String>, String),
}

impl Member {
    pub fn line(&self) -> String {
        match self {
            Member::Field(s, f, t) => format!("field {s}.{f}: {t}"),
            Member::Prop(g, p, t) => format!("prop {g}.{p}: {t}"),
            Member::Callback(g, c, a, r, pure) => format!(
                "{} {g}.{c}({}) -> {r}",
                if *pure { "pure-callback" } else { "callback" },
                a.join(",")
            ),
            Member::Func(g, c, a, r) => format!("fn {g}.{c}({}) -> {r}", a.join(",")),
        }
    }
}

fn params(s: &str) -> Vec<String> {
    let inner = s.trim();
    if inner.is_empty() {
        return vec![];
    }
    inner
        .split(',')
        .map(|p| p.rsplit(':').next().unwrap().trim().to_string())
        .collect()
}

/// Structs, globals and their members of an api.slint text.
pub fn parse(src: &str) -> (Vec<String>, Vec<String>, Vec<Member>) {
    let (mut structs, mut globals, mut out) = (vec![], vec![], vec![]);
    let mut cur: Option<(bool, String)> = None; // (is_struct, name)
    let mut skip = 0i32; // depth inside a function body
    for line in src.lines() {
        let l = line.trim();
        if skip > 0 {
            skip += l.matches('{').count() as i32 - l.matches('}').count() as i32;
            continue;
        }
        if let Some(rest) = l.strip_prefix("export struct ") {
            let n = rest.trim_end_matches('{').trim().to_string();
            structs.push(n.clone());
            cur = Some((true, n));
            continue;
        }
        if let Some(rest) = l.strip_prefix("export global ") {
            let n = rest.trim_end_matches('{').trim().to_string();
            globals.push(n.clone());
            cur = Some((false, n));
            continue;
        }
        if l == "}" {
            cur = None;
            continue;
        }
        let Some((is_struct, name)) = &cur else {
            continue;
        };
        if l.starts_with("//") || l.is_empty() {
            continue;
        }
        if *is_struct {
            if let Some((f, t)) = l.trim_end_matches(',').split_once(':') {
                out.push(Member::Field(
                    name.clone(),
                    f.trim().into(),
                    t.trim().into(),
                ));
            }
            continue;
        }
        let l = l.strip_prefix("public ").unwrap_or(l);
        if let Some(rest) = l
            .strip_prefix("pure function ")
            .or_else(|| l.strip_prefix("function "))
        {
            let (n, rest) = rest.split_once('(').unwrap();
            let (a, rest) = rest.split_once(')').unwrap();
            let r = rest
                .split("->")
                .nth(1)
                .map_or("", |r| r.trim().trim_end_matches('{').trim());
            out.push(Member::Func(
                name.clone(),
                n.trim().into(),
                params(a),
                r.into(),
            ));
            if l.ends_with('{') {
                skip = 1;
            }
            continue;
        }
        let (pure, l2) = match l.strip_prefix("pure ") {
            Some(r) => (true, r),
            None => (false, l),
        };
        if let Some(rest) = l2.strip_prefix("callback ") {
            let (n, rest) = rest.split_once('(').unwrap();
            let (a, rest) = rest.split_once(')').unwrap();
            let r = rest
                .split("->")
                .nth(1)
                .map_or("", |r| r.trim().trim_end_matches(';').trim());
            out.push(Member::Callback(
                name.clone(),
                n.trim().into(),
                params(a),
                r.into(),
                pure,
            ));
            continue;
        }
        for kw in [
            "in-out property ",
            "in property ",
            "out property ",
            "property ",
        ] {
            if let Some(rest) = l.strip_prefix(kw) {
                let rest = rest.strip_prefix('<').unwrap();
                let (t, rest) = rest.split_once('>').unwrap();
                let n: String = rest
                    .trim()
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '-')
                    .collect();
                out.push(Member::Prop(name.clone(), n, t.to_string()));
                break;
            }
        }
    }
    (structs, globals, out)
}

/// The member lines of an api.slint text plus `struct <name>` and `global <name>` lines.
pub fn surface(src: &str) -> BTreeSet<String> {
    let (structs, globals, ms) = parse(src);
    let mut lines: BTreeSet<String> = ms.iter().map(Member::line).collect();
    lines.extend(structs.iter().map(|s| format!("struct {s}")));
    lines.extend(globals.iter().map(|g| format!("global {g}")));
    lines
}

/// The lines of a members list file (blank lines dropped).
pub fn read_list(text: &str) -> BTreeSet<String> {
    text.lines()
        .map(str::to_string)
        .filter(|l| !l.is_empty())
        .collect()
}
