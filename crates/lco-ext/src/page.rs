//! What the Extensions page and its questions say, worked out from the host and the same for every console host (E3-5f.5:
//! moved out of the Hub's `hub_ext.rs` so the Hub and Live share it). No UI types: the callers turn a [`PageRow`] into
//! their own `ExtensionInfo`.

use crate::consent::ConsentScreen;
use crate::host::{ExtHost, ExtInfo, ExtStatus};
use crate::settings::FormRow;
use serde_json::{Value, json};

/// The word of the state of an extension (`ExtensionInfo.state`).
pub fn state_name(i: &ExtInfo) -> &'static str {
    match i.status {
        ExtStatus::Ready if i.running => "running",
        ExtStatus::Ready | ExtStatus::NeedsSetup => "idle",
        ExtStatus::NeedsConsent => "needs-consent",
        ExtStatus::Disabled => "disabled",
        ExtStatus::Crashed => "crashed",
        ExtStatus::Incompatible => "incompatible",
        ExtStatus::Invalid => "error",
    }
}

/// `t` cut to `n` characters, with "..." when something was cut.
pub fn cut(t: &str, n: usize) -> String {
    let one: String = t.chars().take(n).collect();
    if t.chars().count() > n {
        format!("{}...", one.trim_end())
    } else {
        one
    }
}

/// The text of the consent box. The box cuts the bottom of a long text, so what the user must
/// see comes first: what the extension asks for, then the honesty line; the extension's own
/// words (author, summary) come last and each is cut (r22-HC-2).
pub fn consent_body(c: &ConsentScreen) -> String {
    let mut body = String::from("This extension asks to:\n");
    for l in &c.lines {
        body.push_str(&format!("  [{:?}] {}\n", l.risk, l.text));
    }
    body.push('\n');
    body.push_str(c.honesty);
    body.push_str(&format!(
        "\n\nby {}\n{}",
        cut(&c.author, 60),
        cut(&c.summary, 200)
    ));
    body
}

/// One line of what an extension may do.
#[derive(Clone, Debug, PartialEq)]
pub struct PagePermission {
    pub id: String,
    pub label: String,
    pub level: String,
    pub granted: bool,
}

/// One extension of the page.
#[derive(Clone, Debug, PartialEq)]
pub struct PageRow {
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    pub summary: String,
    pub kinds: Vec<String>,
    pub state: String,
    pub enabled: bool,
    pub bundled: bool,
    pub error: String,
    pub permissions: Vec<PagePermission>,
    pub has_settings: bool,
    pub attention: String,
}

/// The rows of the page for the extensions the host lists. It reads the host's locks and files: call it off the UI thread.
pub fn page_rows(host: &ExtHost, infos: &[ExtInfo]) -> Vec<PageRow> {
    infos
        .iter()
        .map(|i| {
            let permissions = host
                .consent_screen(&i.id)
                .map(|c| {
                    c.lines
                        .iter()
                        .enumerate()
                        .map(|(n, l)| PagePermission {
                            id: format!("p{n}"),
                            label: l.text.clone(),
                            level: format!("{:?}", l.risk).to_lowercase(),
                            granted: i.enabled,
                        })
                        .collect()
                })
                .unwrap_or_default();
            PageRow {
                id: i.id.clone(),
                name: i.name.clone(),
                version: i.version.clone(),
                author: i.author.clone(),
                summary: i.summary.clone(),
                kinds: i.kinds.clone(),
                state: state_name(i).into(),
                enabled: i.enabled,
                bundled: i.bundled,
                error: i
                    .incompatible
                    .clone()
                    .unwrap_or_else(|| i.last_error.clone()),
                permissions,
                has_settings: host.settings_form(&i.id).is_some_and(|f| !f.is_empty()),
                attention: if i.needs_setup.is_empty() {
                    String::new()
                } else {
                    format!("needs setup: {}", i.needs_setup.join(", "))
                },
            }
        })
        .collect()
}

/// The question asked before an extension is allowed to run.
#[derive(Clone, Debug, PartialEq)]
pub struct ConsentAsk {
    pub id: String,
    pub title: String,
    pub body: String,
    /// The hash of the screen shown: "Allow" is checked against it, not against a newer screen
    pub shown: Option<String>,
}

/// What a step of the page did, for the host to show.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// A line for the notice
    Said(String),
    /// A refusal or a failure, in the host's own words
    Failed(String),
    /// The extension needs consent first: ask this
    Ask(ConsentAsk),
    /// A text that may be a command: ask this before it is saved
    Command(CommandAsk),
    /// The extension is gone (or never was): nothing to say
    Nothing,
}

fn enable_step(host: &ExtHost, id: &str) -> Step {
    let r = host.enable(id);
    let name = host.info(id).map(|i| i.name).unwrap_or_default();
    match r {
        Ok(()) => Step::Said(format!("{name} is on")),
        Err(m) => Step::Failed(m),
    }
}

/// The Extensions page's switch: off, on, or the consent question when the extension has not been allowed yet. Blocks: run it off
/// the UI thread.
pub fn set_enabled(host: &ExtHost, id: &str, enabled: bool) -> Step {
    let Some(info) = host.info(id) else {
        return Step::Nothing;
    };
    if !enabled {
        return match host.disable(id) {
            Ok(()) => Step::Said(off_text(&info.name, &info.kinds)),
            Err(m) => Step::Failed(m),
        };
    }
    if info.status == ExtStatus::NeedsConsent {
        return match host.consent_prompt(id) {
            Some(c) => Step::Ask(ConsentAsk {
                id: id.into(),
                title: format!("Allow {}?", cut(&c.name, 60)),
                body: consent_body(&c),
                shown: (!c.hash.is_empty()).then(|| c.hash.clone()),
            }),
            None => Step::Nothing,
        };
    }
    enable_step(host, id)
}

/// What is said when an extension was switched off. The host only stops it: what a mod manager put into a game stays there,
/// and the user cannot see that from the switch.
fn off_text(name: &str, kinds: &[String]) -> String {
    if kinds.iter().any(|k| k == "mods") {
        format!("{name} is off. Mods that are in the game stay there.")
    } else {
        format!("{name} is off")
    }
}

/// "Allow" was pressed: checked against the screen that was shown, then the extension is turned on.
pub fn allow(host: &ExtHost, id: &str, shown: Option<&str>) -> Step {
    match host.grant_consent_shown(id, shown) {
        Ok(()) => enable_step(host, id),
        Err(m) => Step::Failed(m),
    }
}

/// The question about removing an extension: title, text and the button. `None` for a bundled one (it stays) and for an unknown id.
pub fn remove_question(
    infos: &[ExtInfo],
    id: &str,
) -> Option<(String, &'static str, &'static str)> {
    let i = infos.iter().find(|i| i.id == id)?;
    if i.bundled {
        return None;
    }
    Some((
        format!("Remove {}?", i.name),
        "The extension is deleted with its settings, saved keys, saved answers and data folder. A folder you added by hand is kept.",
        "Remove",
    ))
}

/// "Remove" was pressed.
pub fn remove(host: &ExtHost, id: &str) -> Step {
    match host.remove(id, true) {
        Ok(()) => Step::Said("Extension removed".into()),
        Err(m) => Step::Failed(m),
    }
}

// ----- the settings page of an extension (E3-5f.6) -----

/// What an extension's settings page holds, the same for every console host. The rows are the host's own (`FormRow`: key, kind,
/// label, help, value, options, bounds, `secret_set`, `visible`, `missing`); a secret's value is never in them, only whether
/// one is set.
#[derive(Clone, Debug, PartialEq)]
pub struct SettingsView {
    pub id: String,
    pub name: String,
    pub summary: String,
    /// every row; the caller shows the ones with `visible`
    pub rows: Vec<FormRow>,
    pub has_secret: bool,
    /// the app-wide switch "Store keys in a private file" (only meaningful with a secret row)
    pub keys_in_file: bool,
    /// where keys go right now, in plain words; empty without a secret row
    pub keys_location: String,
}

/// The page of an extension's settings; `None` when the extension is unknown or has no settings. Reads files and may wait for the
/// keyring: run it off the UI thread.
pub fn settings_view(host: &ExtHost, id: &str) -> Option<SettingsView> {
    let rows = host.settings_form(id)?;
    if rows.is_empty() {
        return None;
    }
    let info = host.info(id)?;
    let has_secret = rows.iter().any(|r| r.kind == "secret");
    Some(SettingsView {
        id: id.into(),
        name: info.name,
        summary: info.summary,
        has_secret,
        keys_in_file: has_secret && host.keys_in_file(),
        keys_location: if has_secret {
            host.keys_location()
        } else {
            String::new()
        },
        rows,
    })
}

/// A number as the setting stores it: the shortest decimal of the f32, so 0.3 is stored as 0.3 and not 0.30000001192...
pub fn number_json(n: f32) -> Value {
    json!(n.to_string().parse::<f64>().unwrap_or(f64::from(n)))
}

/// The question before a text that may name a program is saved (the same words in every host).
#[derive(Clone, Debug, PartialEq)]
pub struct CommandAsk {
    pub id: String,
    pub key: String,
    pub title: &'static str,
    pub body: &'static str,
    pub label: String,
    pub old: String,
    pub new: String,
    /// "From <extension>"
    pub source: String,
}

/// Does saving `new` for this row need the question? Only a free text or a path that may be a command does (see
/// [`is_command_like`]), and an empty text never.
pub fn command_ask(host: &ExtHost, id: &str, key: &str, new: &str) -> Option<CommandAsk> {
    if new.is_empty() {
        return None;
    }
    let row = host.settings_form(id)?.into_iter().find(|r| r.key == key)?;
    if !is_command_like(key, &row.kind, host.can_run_programs(id)) {
        return None;
    }
    let name = host.info(id).map(|i| i.name).unwrap_or_else(|| id.into());
    Some(CommandAsk {
        id: id.into(),
        key: key.into(),
        title: "Save this command?",
        body: "The extension may run this as a program. Save it only if you typed it yourself.",
        label: if row.label.is_empty() {
            key.into()
        } else {
            row.label
        },
        old: setting_text(&row.value),
        new: new.into(),
        source: format!("From {}", cut(&name, 60)),
    })
}

/// Saves one setting. A text that may be a command asks first unless `confirmed`. Never logs the value (it may be a key).
pub fn save_setting(host: &ExtHost, id: &str, key: &str, value: Value, confirmed: bool) -> Step {
    if !confirmed
        && let Some(t) = value.as_str()
        && let Some(a) = command_ask(host, id, key, t)
    {
        return Step::Command(a);
    }
    match host.set_setting(id, key, value) {
        Ok(()) => Step::Nothing,
        Err(m) => Step::Failed(m),
    }
}

/// The value of a multiselect row after option `at` is switched: the values of the options that are on.
pub fn multi_toggle(row: &FormRow, at: usize, on: bool) -> Value {
    let now: Vec<&str> = row
        .value
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    json!(
        row.options
            .iter()
            .enumerate()
            .filter(|(i, o)| if *i == at {
                on
            } else {
                now.contains(&o.value.as_str())
            })
            .map(|(_, o)| o.value.clone())
            .collect::<Vec<_>>()
    )
}

/// The app-wide switch "Store keys in a private file".
pub fn set_keys_in_file(host: &ExtHost, on: bool) -> Step {
    match host.set_store_keys_in_file(on) {
        Ok(()) => Step::Nothing,
        Err(m) => Step::Failed(m),
    }
}

/// A button row: the extension is asked; its toast, if any, is the answer. Blocks while the extension works.
pub fn press(host: &ExtHost, id: &str, key: &str) -> Step {
    match host.press_button(id, key) {
        Ok(v) => match v["toast"]["text"].as_str() {
            Some(t) if !t.is_empty() => Step::Said(cut(t, 200)),
            _ => Step::Nothing,
        },
        Err(e) => Step::Failed(e.to_string()),
    }
}

/// A stored setting as the window's "old" text: a text as it is, nothing for no value, any other
/// value in its JSON form.
pub fn setting_text(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// Words in a setting key that say it holds something to run.
const COMMAND_WORDS: &[&str] = &[
    "command",
    "cmd",
    "exec",
    "executable",
    "script",
    "program",
    "shell",
    "args",
    "arguments",
    "launch",
    "binary",
    "helper",
    "wrapper",
];

/// The words of a key: split at anything that is not a letter or digit and at a lower-to-upper
/// step (`prefixCommand` is `prefix`, `command`).
fn key_words(key: &str) -> Vec<String> {
    let mut words = vec![];
    let mut cur = String::new();
    let mut prev_lower = false;
    for c in key.chars() {
        if !c.is_alphanumeric() {
            if !cur.is_empty() {
                words.push(std::mem::take(&mut cur));
            }
            prev_lower = false;
            continue;
        }
        if c.is_uppercase() && prev_lower && !cur.is_empty() {
            words.push(std::mem::take(&mut cur));
        }
        prev_lower = c.is_lowercase();
        cur.extend(c.to_lowercase());
    }
    if !cur.is_empty() {
        words.push(cur);
    }
    words
}

/// Does saving this setting need the host's own question? Only a free text or a path can name a
/// program. It does when the key says so by a whole word (`description` is not `script`), or when
/// the extension may run programs at all, because then any text might be one (r22-HC-6).
pub fn is_command_like(row: &str, kind: &str, can_run_programs: bool) -> bool {
    if !matches!(kind, "text" | "path") {
        return false;
    }
    can_run_programs
        || key_words(row)
            .iter()
            .any(|w| COMMAND_WORDS.contains(&w.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::consent::{ConsentLine, Risk};

    #[test]
    fn switching_a_mod_manager_off_says_that_the_mods_stay() {
        let k = |k: &str| vec![k.to_string()];
        assert_eq!(off_text("A", &k("metadata")), "A is off");
        assert_eq!(
            off_text("A", &k("mods")),
            "A is off. Mods that are in the game stay there."
        );
    }

    fn first_line_of_words(b: &str) -> usize {
        b.find("by An author").unwrap()
    }

    #[test]
    fn the_permission_lines_come_before_the_summary_and_the_author() {
        let c = ConsentScreen {
            name: "Ext".into(),
            author: "An author".into(),
            summary: "A long summary of what it does".into(),
            hash: String::new(),
            version: "1".into(),
            lines: vec![
                ConsentLine {
                    risk: Risk::High,
                    text: "run programs".into(),
                },
                ConsentLine {
                    risk: Risk::Low,
                    text: "read your library".into(),
                },
            ],
            origin: "user",
            replaces_bundled: false,
            honesty: "It runs with your rights.",
            default_button: "Cancel",
        };
        let b = consent_body(&c);
        let first_line = b.find("run programs").unwrap();
        assert!(first_line < b.find("A long summary").unwrap(), "{b}");
        assert!(first_line < b.find("by An author").unwrap(), "{b}");
        assert!(b.starts_with("This extension asks to:\n"), "{b}");
        // the honesty line is next, before the extension's own words
        assert!(
            b.find("It runs with your rights.").unwrap() < first_line_of_words(&b),
            "{b}"
        );
    }

    #[test]
    fn cut_marks_what_it_cut() {
        assert_eq!(cut("abcdef", 3), "abc...");
        assert_eq!(cut("abc", 3), "abc");
    }
}
