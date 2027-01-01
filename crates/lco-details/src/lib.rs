//! What Foyer knows of the pages the details of games come from (docs/components.md, "Game details"): which they are, what is asked,
//! and how their answers are read. They change without asking us, so this can be replaced without a new Foyer: [`Set::current`] is the
//! version in use, and without one what is built into the program.
//!
//! - [`Set`] is the sheet `details.json`: the hosts, the sources with what they know and when they are asked, the stores of trailers,
//!   and what `yt-dlp` is told. Reading it starts nothing.
//! - [`answer`] is the code that asks and reads. Built in, it runs inside Foyer. A newer version is a program of its own,
//!   `foyer-details`, that is started when something is asked and ends after a minute without work ([`mod@client`]).
//!
//! **It opens no connection and sees no key.** Whatever it wants from a page it asks of its [`Host`]: Foyer, which holds the list of
//! hosts, the pauses between two questions, the cache, and the user's own keys of IGDB, which it adds itself, to IGDB's address only.
//!
//! What stays in Foyer is that other side of the interface `details 1.0`, how the answers of several sources become one
//! (`lco_ext::metadata`), the times that cannot be true, and everything that is shown. SPDX-License-Identifier: GPL-3.0-only

pub mod client;
pub mod films;
pub mod intros;
pub mod news;
pub mod pages;
pub mod papers;
pub mod serve;
mod sheet;
pub mod text;

pub use sheet::{Film, ID, INTERFACE, PROGRAM, SHEET, Set, Sheet, Shelf, Source, Tube};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// One question to a page.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ask {
    pub url: String,
    pub headers: BTreeMap<String, String>,
    /// with one it is a POST
    pub body: Option<String>,
    /// whose key belongs to it ("igdb"); Foyer adds it
    pub key: String,
    /// it may wait longer for its turn
    pub patient: bool,
    /// the answer may be many megabytes
    pub large: bool,
}

impl Ask {
    pub fn page(url: &str) -> Ask {
        Ask {
            url: url.into(),
            ..Ask::default()
        }
    }
    pub fn json(url: &str) -> Ask {
        let accept = ("Accept".to_string(), "application/json".to_string());
        Ask {
            headers: BTreeMap::from([accept]),
            ..Ask::page(url)
        }
    }
}

/// Why there is no answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "text", rename_all = "kebab-case")]
pub enum No {
    NotFound,
    /// the key is wrong or missing, or the page does not want to say
    Unauthorized(String),
    /// after so many seconds
    RateLimited(Option<u64>),
    Unavailable(String),
    Denied(String),
    Other(String),
    /// nobody waits for it any more
    Stopped,
}

/// Who asks for us: Foyer.
pub trait Host {
    /// The text a page answers.
    fn send(&self, ask: &Ask) -> Result<String, No>;
    /// What was kept under this name, and whether it still counts.
    fn kept(&self, name: &str) -> Option<(Value, bool)>;
    fn keep(&self, name: &str, v: &Value, ttl_s: i64);
    /// What is known already, before all of it is.
    fn tell(&self, v: Value);
    /// Nobody waits for it any more.
    fn stopped(&self) -> bool;
}

pub(crate) fn parse(t: &str) -> Result<Value, No> {
    serde_json::from_str(t).map_err(|e| No::Other(format!("not the expected answer: {e}")))
}

pub(crate) fn json(host: &dyn Host, url: &str) -> Result<Value, No> {
    parse(&host.send(&Ask::json(url))?)
}

/// A text as a part of an address.
pub fn enc(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    for b in t.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Days since 1970.
pub(crate) fn day_number(y: i32, m: u32, d: u32) -> i64 {
    let (y, m) = (i64::from(y) - i64::from(m <= 2), i64::from(m));
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(d) - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

/// Everything that can be asked:
///
/// | `what` | `with` | the answer |
/// |---|---|---|
/// | a source's id | [`pages::Game`] | [`pages::Answer`] |
/// | `players` | Steam's number | a number |
/// | `news` | Steam's number | [`news::News`] |
/// | `papers` | the game's name | [`news::News`]; before that, what is there already |
/// | `intros` | nothing | a list of [`intros::Post`] |
pub fn answer(host: &dyn Host, what: &str, with: &Value) -> Result<Value, No> {
    answer_with(&Set::built_in(), host, what, with)
}

pub(crate) fn answer_with(
    set: &Set,
    host: &dyn Host,
    what: &str,
    with: &Value,
) -> Result<Value, No> {
    let text = || with.as_str().ok_or(No::Other("no text".into()));
    match what {
        "players" => Ok(json!(news::players(host, text()?)?)),
        "news" => Ok(json!(news::news(host, text()?))),
        "papers" => Ok(json!(papers::news(host, text()?))),
        "intros" => Ok(json!(intros::catalogue(host, &set.intros)?)),
        id => {
            let g: pages::Game =
                serde_json::from_value(with.clone()).map_err(|e| No::Other(e.to_string()))?;
            Ok(json!(pages::page(host, id, &g)?))
        }
    }
}

/// [`answer`] by the version in use.
pub fn ask<T: serde::de::DeserializeOwned>(
    host: &dyn Host,
    what: &str,
    with: &Value,
) -> Result<T, No> {
    client::ask(&Set::current(), host, what, with)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_in_an_address() {
        assert_eq!(enc("Tom & Jerry's é/1"), "Tom+%26+Jerry%27s+%C3%A9%2F1");
        assert_eq!(enc("a-b_c.d*"), "a-b_c.d*");
    }

    #[test]
    fn a_no_is_written_plainly() {
        for (no, t) in [
            (No::NotFound, json!({"kind": "not-found"})),
            (
                No::Unavailable("answer 400".into()),
                json!({"kind": "unavailable", "text": "answer 400"}),
            ),
            (
                No::RateLimited(Some(60)),
                json!({"kind": "rate-limited", "text": 60}),
            ),
        ] {
            assert_eq!(json!(no), t);
            assert_eq!(serde_json::from_value::<No>(t).unwrap(), no);
        }
    }
}
