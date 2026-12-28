//! Text and values from an extension, cleaned before the app shows them.

use super::*;

/// Text from an extension that the app shows: control characters (escape sequences) and bidi
/// overrides are dropped, a tab or carriage return becomes a space, then it is cut to `max` chars.
pub(super) fn cut(v: &Value, max: usize) -> Option<String> {
    v.as_str().map(|s| plain_text(s, max))
}

/// Text from an extension as the app may show it: at most `max` characters, newlines kept, tabs as spaces, and no
/// character that must not be shown (controls, bidi overrides, zero-width and format characters; see
/// [`crate::manifest::is_unsafe_display_char`]). The console's bridge and the Mods slot use it too (protocol 1.2).
pub fn plain_text(s: &str, max: usize) -> String {
    let cs: Vec<char> = s.chars().collect();
    cs.iter()
        .enumerate()
        .filter_map(|(i, &c)| match c {
            '\n' => Some('\n'),
            '\t' | '\r' => Some(' '),
            c if crate::manifest::display_char_is_unsafe(
                i.checked_sub(1).map(|j| cs[j]),
                c,
                cs.get(i + 1).copied(),
            ) =>
            {
                None
            }
            c => Some(c),
        })
        .take(max)
        .collect()
}

/// What the dialog of `host.ui.prompt` gets: a known kind only, clean and short text, and
/// `from`, the extension's name, which the dialog must show so that the text cannot pass for
/// the app's own. A `confirm` is a question of the app's own window (spec 8.4, D69; protocol.md
/// 9.1): its title and body are cut together by the extension text rule
/// ([`crate::consent::prompt_text`]: the title one line, both at most 6 lines and 300
/// characters, the cut marked "..."), the words [`crate::consent::ExtQuestion::prompt`] shows,
/// and it carries no `choices` and a null `default`: extension text never sets a button or the
/// default button (Cancel is the default). `choose` and `input` keep the limits of protocol.md
/// 6 (title 100 on one line, body 2000) and their choices and default.
/// `None` for a request that is not a prompt (answered `cancelled`).
pub fn sanitize_prompt(params: &Value, from: &str) -> Option<Value> {
    let o = params.as_object()?;
    let kind = o.get("kind").and_then(|k| k.as_str())?;
    if !["confirm", "choose", "input"].contains(&kind) {
        return None;
    }
    let one_line = |t: String| t.replace('\n', " ");
    let (title, body) = if kind == "confirm" {
        let text = |k: &str| o.get(k).and_then(|t| t.as_str()).unwrap_or("");
        crate::consent::prompt_text(text("title"), text("body"))
    } else {
        (
            one_line(o.get("title").and_then(|t| cut(t, 100)).unwrap_or_default()),
            o.get("body").and_then(|t| cut(t, 2000)).unwrap_or_default(),
        )
    };
    let confirm = kind == "confirm";
    let choices: Vec<String> = o
        .get("choices")
        .filter(|_| !confirm)
        .and_then(|c| c.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|c| cut(c, 100))
                .map(one_line)
                .take(50)
                .collect()
        })
        .unwrap_or_default();
    Some(json!({
        "kind": kind,
        "from": crate::consent::clean_display(from),
        "title": title,
        "body": body,
        "choices": choices,
        "default": o.get("default").filter(|_| !confirm)
            .and_then(|d| cut(d, 200).map(Value::String)
                .or_else(|| (d.is_boolean() || d.is_number()).then(|| d.clone())))
            .unwrap_or(Value::Null),
        "secret": o.get("secret").and_then(|b| b.as_bool()).unwrap_or(false),
    }))
}

/// What an extension answers to `actions.invoke` / `settings.invoke` is shown or acted on by the
/// app, so the host keeps only what is valid: toast text up to 300 chars, one dialog (title 100,
/// body 2000, at most 3 buttons of 30), `open_url` only when it is a plain https link (a link
/// to steam://, file:// or lutris: is blocked and says so in a toast), `refresh` from a short
/// list, a `job` id. Anything else is dropped.
pub fn sanitize_action_result(v: Value) -> Value {
    let Some(obj) = v.as_object() else {
        return json!({});
    };
    let mut out = Map::new();
    if let Some(t) = obj.get("toast").and_then(|t| t.as_object())
        && let Some(text) = t.get("text").and_then(|x| cut(x, 300))
    {
        let kind = t
            .get("kind")
            .and_then(|k| k.as_str())
            .filter(|k| ["info", "ok", "warn", "error"].contains(k))
            .unwrap_or("info");
        out.insert("toast".into(), json!({"text": text, "kind": kind}));
    }
    if let Some(d) = obj.get("dialog").and_then(|d| d.as_object()) {
        let buttons: Vec<String> = d
            .get("buttons")
            .and_then(|b| b.as_array())
            .map(|a| a.iter().filter_map(|b| cut(b, 30)).take(3).collect())
            .unwrap_or_default();
        out.insert(
            "dialog".into(),
            json!({
                "title": d.get("title").and_then(|t| cut(t, 100)).unwrap_or_default(),
                "body": d.get("body").and_then(|t| cut(t, 2000)).unwrap_or_default(),
                "buttons": if buttons.is_empty() { vec!["OK".to_string()] } else { buttons },
            }),
        );
    }
    if let Some(u) = obj.get("open_url").and_then(|u| u.as_str()) {
        let ok = u.len() <= 2048
            && !u.contains('\\')
            && url::Url::parse(u).is_ok_and(|p| {
                p.scheme() == "https"
                    && p.host_str().is_some_and(|h| !h.is_empty())
                    && p.username().is_empty()
                    && p.password().is_none()
            });
        if ok {
            out.insert("open_url".into(), json!(u));
        } else if !out.contains_key("toast") {
            out.insert(
                "toast".into(),
                json!({"text": "A link that is not a plain https address was blocked", "kind": "warn"}),
            );
        }
    }
    if let Some(r) = obj.get("refresh").and_then(|r| r.as_array()) {
        let r: Vec<&str> = r
            .iter()
            .filter_map(|x| x.as_str())
            .filter(|x| ["metadata", "library", "achievements", "panels", "mods"].contains(x))
            .take(4)
            .collect();
        if !r.is_empty() {
            out.insert("refresh".into(), json!(r));
        }
    }
    if let Some(id) = obj
        .get("job")
        .and_then(|j| j.get("id"))
        .and_then(|i| cut(i, 80))
    {
        out.insert("job".into(), json!({"id": id}));
    }
    Value::Object(out)
}
