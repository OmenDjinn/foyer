//! The masking of secret-looking values (D40, spec 4.4 step 9, D55), in Rust for the overwritten-edit
//! watch ([`crate::yaml_watch`]). It is a port of the helper's `helper/lco_helper/mask.py`, rule for
//! rule, and `mask_matches_the_helper` runs both on one table of cases.
//!
//! A name is secret when it contains `KEY`, `TOKEN`, `SECRET`, `PASSWORD` or `PASSWD` (any case). The value
//! of such an option or env variable, and in free text the value part of every `NAME=value`,
//! `--NAME=value` and `--NAME value` token with such a `NAME`, becomes `***`. No hash of any value is
//! kept anywhere (D79).

use serde_json::Value;
use std::sync::LazyLock;

/// The words that make a name secret (any case).
pub const SECRET_WORDS: [&str; 5] = ["KEY", "TOKEN", "SECRET", "PASSWORD", "PASSWD"];
/// What a secret value becomes.
pub const MASK: &str = "***";

// Python's `\s` on text also takes U+001C to U+001F, which Rust's Unicode `\s` does not.
const WS: &str = r"[\s\x1C-\x1F]";
const NOT_WS: &str = r"[^\s\x1C-\x1F]";

/// `NAME=value`, `-NAME=value`, `--NAME=value`; the value is a quoted string or the rest of the token.
static ASSIGN: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(&format!(
        r#"(^|{WS})(-{{0,2}})([A-Za-z_][A-Za-z0-9_.\-]*)=("[^"]*"|'[^']*'|{NOT_WS}*)"#
    ))
    .expect("the ASSIGN pattern")
});

/// `--NAME value`; the value is a token that does not start with `--` (the next option) and is not a
/// lone `-`: one that starts with one dash (`--token -abc`) is a value too (review 1 of the build,
/// p4-rv1-code-13 (d): it was left in clear). The helper's `mask.py` has the same pattern.
static SPACED: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(&format!(
        r#"(^|{WS})--([A-Za-z_][A-Za-z0-9_.\-]*)({WS}+)("[^"]*"|'[^']*'|-?[^\s\x1C-\x1F\-]{NOT_WS}*)"#
    ))
    .expect("the SPACED pattern")
});

/// Does `name` hold one of [`SECRET_WORDS`] (any case)?
pub fn is_secret_name(name: &str) -> bool {
    let upper = name.to_uppercase();
    SECRET_WORDS.iter().any(|w| upper.contains(w))
}

/// Free text with the value part of every secret `NAME=value`, `--NAME=value` and `--NAME value` token
/// replaced by [`MASK`].
pub fn mask_text(text: &str) -> String {
    let assigned = ASSIGN.replace_all(text, |c: &regex::Captures| {
        if is_secret_name(&c[3]) && !c[4].is_empty() {
            format!("{}{}{}={MASK}", &c[1], &c[2], &c[3])
        } else {
            c[0].to_string()
        }
    });
    SPACED
        .replace_all(&assigned, |c: &regex::Captures| {
            if is_secret_name(&c[2]) {
                format!("{}--{}{}{MASK}", &c[1], &c[2], &c[3])
            } else {
                c[0].to_string()
            }
        })
        .into_owned()
}

/// The masked form of `value` for the option or variable `name` (`mask_value` of the helper): null and
/// booleans stay; under a secret name a mapping keeps its keys with every value that is not null or
/// empty masked, and any other value that is not empty becomes [`MASK`]; else a mapping is masked entry
/// by entry (each entry under its own name), a list item by item, a string as free text.
pub fn mask_value(name: &str, value: &Value) -> Value {
    match value {
        Value::Null | Value::Bool(_) => value.clone(),
        _ if is_secret_name(name) => match value {
            Value::Object(m) => Value::Object(
                m.iter()
                    .map(|(k, v)| {
                        let keep = v.is_null() || v.as_str() == Some("");
                        (k.clone(), if keep { v.clone() } else { MASK.into() })
                    })
                    .collect(),
            ),
            Value::String(s) if s.is_empty() => value.clone(),
            _ => MASK.into(),
        },
        Value::Object(m) => Value::Object(
            m.iter()
                .map(|(k, v)| (k.clone(), mask_value(k, v)))
                .collect(),
        ),
        Value::Array(a) => Value::Array(a.iter().map(|v| mask_value(name, v)).collect()),
        Value::String(s) => Value::String(mask_text(s)),
        Value::Number(_) => value.clone(),
    }
}

/// How a value saved as masked text compares with what the file holds now (`compare` of the helper).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compared {
    /// The file holds the saved text, and nothing in it is secret.
    Equal,
    /// The masked texts differ: the value changed (a secret that was set and is now gone counts).
    Differs,
    /// The texts are equal only after masking: a secret is set, but whether it is the saved one cannot
    /// be told ("Cannot compare a secret value", 6.2).
    Unknown,
}

/// Does the file still hold a value that was saved as `saved_masked` (masked text) for `name`, now that
/// it holds `current`?
pub fn compare(name: &str, saved_masked: &Value, current: &Value) -> Compared {
    let current_masked = mask_value(name, current);
    if &current_masked != saved_masked {
        Compared::Differs
    } else if &current_masked != current {
        Compared::Unknown
    } else {
        Compared::Equal
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// (name, value) cases, the D40 spellings and the edges of the patterns.
    fn cases() -> Vec<(&'static str, Value)> {
        vec![
            ("args", json!("--token=s3cr3t-1 --fast")),
            (
                "args",
                json!("--password hunter2 -x MY_SECRET='a b' TOKEN=t"),
            ),
            ("args", json!("-a -b")),
            ("args", json!("--api-key \"two words\" --keyboard=us")),
            ("args", json!("--secret -v --apikey=")),
            (
                "args",
                json!("--token -abc123 --fast --api-key --verbose -k3y --secret - x"),
            ),
            (
                "args",
                json!("A=1 API_KEY=2  B_TOKEN=\"x y\" --passwd\t\tp"),
            ),
            ("args", json!("KEY=\"unclosed rest")),
            ("args", json!("x--token=v y")),
            ("args", json!("--token=a=b --monkey=ok PASSWD='q'")),
            ("args", json!("--KeY ü --token\u{1c}v")),
            ("args", json!("--ßecret=1 --password=Ä")),
            ("prefix_command", json!("env STEAM_API_KEY=abc gamemoderun")),
            (
                "env",
                json!({"DXVK_HUD": "fps", "STEAM_API_KEY": "s3cr3t", "EMPTY_KEY": "", "X": "Y=1 TOKEN=2"}),
            ),
            ("API_KEY", json!("abc")),
            ("API_KEY", json!("")),
            ("API_KEY", json!(5)),
            ("API_KEY", json!(true)),
            ("API_KEY", json!(null)),
            ("API_KEY", json!(["a", "b"])),
            (
                "my_token",
                json!({"a": "x", "b": null, "c": "", "d": 0, "e": false}),
            ),
            ("overrides", json!({"d3d9": "n,b", "SECRET": "s"})),
            ("args", json!(["--token=1", "plain", {"PASSWORD": "p"}])),
            ("fps_limit", json!(60)),
            ("args", json!(1.5)),
        ]
    }

    #[test]
    fn mask_matches_the_helper() {
        // the helper's own mask.py on the same table: the port must give the same text for every case
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let py = root.join("helper/lco_helper/mask.py");
        let table: Vec<Value> = cases().iter().map(|(n, v)| json!([n, v])).collect();
        let code = "import importlib.util, json, sys\n\
                    spec = importlib.util.spec_from_file_location('mask', sys.argv[1])\n\
                    m = importlib.util.module_from_spec(spec)\n\
                    spec.loader.exec_module(m)\n\
                    cases = json.loads(sys.stdin.read())\n\
                    print(json.dumps([[m.mask_value(n, v), m.compare(n, m.mask_value(n, v), v)] for n, v in cases]))";
        let mut child = std::process::Command::new("python3")
            .args(["-I", "-c", code])
            .arg(&py)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("python3");
        use std::io::Write;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(serde_json::to_string(&table).unwrap().as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success(), "mask.py did not run");
        let theirs: Vec<(Value, String)> = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(theirs.len(), cases().len());
        let word = |c: Compared| match c {
            Compared::Equal => "equal",
            Compared::Differs => "differs",
            Compared::Unknown => "unknown",
        };
        for ((name, value), (masked, cmp)) in cases().iter().zip(&theirs) {
            let ours = mask_value(name, value);
            assert_eq!(&ours, masked, "{name} {value}");
            assert_eq!(word(compare(name, &ours, value)), cmp, "{name} {value}");
        }
    }

    #[test]
    fn mask_texts_of_d40() {
        assert_eq!(
            mask_text("--password hunter2 -x MY_SECRET='a b' TOKEN=t"),
            "--password *** -x MY_SECRET=*** TOKEN=***"
        );
        // a value that starts with one dash (p4-rv1-code-13 (d)); the next option and a lone dash
        // are no value
        assert_eq!(
            mask_text("--token -abc123 --api-key --verbose --secret - x"),
            "--token *** --api-key --verbose --secret - x"
        );
        assert_eq!(mask_text("--token=s3cr3t-1 --fast"), "--token=*** --fast");
        assert_eq!(mask_text("-a -b"), "-a -b");
        assert!(is_secret_name("steam_api_key") && !is_secret_name("fps_limit"));
        // "contains", as in the helper: a name with KEY anywhere in it counts
        assert!(is_secret_name("keyboard_layout"));
        let saved = mask_value("args", &json!("--token=s3cr3t-1 --fast"));
        assert_eq!(
            compare("args", &saved, &json!("--token=s3cr3t-2 --fast")),
            Compared::Unknown
        );
        assert_eq!(
            compare("args", &saved, &json!("--token=s3cr3t-2 --slow")),
            Compared::Differs
        );
        assert_eq!(
            compare("args", &json!("-a -b"), &json!("-a -b")),
            Compared::Equal
        );
        assert_eq!(
            compare("env", &json!({"API_KEY": "***"}), &json!({})),
            Compared::Differs,
            "a secret that is gone"
        );
    }
}
