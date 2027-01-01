//! The way out to the pages the facts of a game come from. Only these hosts and those of the part `details` in use
//! (`lco_details`), only https, no redirects, and nothing is said about who asks. SPDX-License-Identifier: GPL-3.0-only
use lco_ext::broker::{TokenBucket, Transport, WireReq};
use lco_ext::registry::SourceError;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use url::Url;

/// Foyer's own hosts, what each may be asked per second, and how many times in a row. The others are in the sheet of the part.
const HOSTS: [(&str, f64, f64); 15] = [
    // Nexus Mods (1.31): the API and its two picture hosts
    ("api.nexusmods.com", 2.0, 6.0),
    ("staticdelivery.nexusmods.com", 4.0, 12.0),
    ("images.nexusmods.com", 4.0, 12.0),
    // the token for the user's own keys of IGDB, which are said to nobody else
    ("id.twitch.tv", 0.2, 2.0),
    // the pictures of Steam's games
    ("shared.akamai.steamstatic.com", 6.0, 40.0),
    ("clan.akamai.steamstatic.com", 6.0, 40.0),
    ("cdn.akamai.steamstatic.com", 6.0, 40.0),
    // the pictures of the user's friends, and of an achievement in a notice
    ("avatars.fastly.steamstatic.com", 12.0, 80.0),
    ("shared.fastly.steamstatic.com", 6.0, 40.0),
    ("cdn.cloudflare.steamstatic.com", 6.0, 40.0),
    // the covers of what Spotify plays
    ("i.scdn.co", 6.0, 40.0),
    ("mosaic.scdn.co", 6.0, 40.0),
    ("image-cdn-ak.spotifycdn.com", 6.0, 40.0),
    ("image-cdn-fa.spotifycdn.com", 6.0, 40.0),
    // the startup intros
    ("cdn.steamdeckrepo.com", 4.0, 16.0),
];
/// How often this host may be asked. `None`: never.
fn host(url: &Url) -> Option<(String, f64, f64)> {
    let h = url.host_str()?;
    let own = HOSTS.iter().find(|x| x.0 == h);
    own.map(|x| (x.0.to_string(), x.1, x.2)).or_else(|| {
        let set = lco_details::Set::current();
        set.hosts.iter().find(|x| x.0 == h).cloned()
    })
}
const AGENT: &str = "GameInfo/1.0";
/// no answer that is text is larger
const TEXT: usize = 4 << 20;
/// but the list of all startup intros
const LARGE: usize = 32 << 20;

pub struct Net {
    transport: Arc<dyn Transport>,
    gates: Mutex<HashMap<String, Arc<TokenBucket>>>,
}

impl Net {
    pub fn new(transport: Arc<dyn Transport>) -> Net {
        Net {
            transport,
            gates: Mutex::default(),
        }
    }
    pub fn knows(url: &str) -> bool {
        Url::parse(url).is_ok_and(|u| {
            u.scheme() == "https"
                && u.port().is_none()
                && u.username().is_empty()
                && host(&u).is_some()
        })
    }
    /// When it may be asked.
    fn gate(&self, url: &str, wait: u64, stop: &dyn Fn() -> bool) -> Result<Url, SourceError> {
        if !Net::knows(url) {
            return Err(SourceError::Denied(
                "the address is not one of those asked".into(),
            ));
        }
        let url = Url::parse(url).map_err(|e| SourceError::Other(e.to_string()))?;
        let Some(host) = host(&url) else {
            return Err(SourceError::Denied(String::new()));
        };
        let gate = self
            .gates
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(host.0)
            .or_insert_with(|| Arc::new(TokenBucket::new(host.1, host.2)))
            .clone();
        match gate.take_unless(Duration::from_secs(wait), stop) {
            Some(true) => Ok(url),
            _ => Err(SourceError::RateLimited(Some(10))),
        }
    }
    fn send(
        &self,
        method: &str,
        url: &str,
        headers: &[(&str, &str)],
        body: &str,
        max: usize,
    ) -> Result<Vec<u8>, SourceError> {
        let url = self.gate(url, 6, &|| false)?;
        self.ask(method, url, headers, body, max)
    }
    fn ask(
        &self,
        method: &str,
        url: Url,
        headers: &[(&str, &str)],
        body: &str,
        max: usize,
    ) -> Result<Vec<u8>, SourceError> {
        let mut h = vec![("User-Agent".to_string(), AGENT.to_string())];
        h.extend(headers.iter().map(|(k, v)| (k.to_string(), v.to_string())));
        let r = self
            .transport
            .send(&WireReq {
                method: method.into(),
                url,
                headers: h,
                body: body.as_bytes().to_vec(),
                timeout: Duration::from_secs(if max > TEXT { 60 } else { 15 }),
                max_bytes: max,
            })
            .map_err(|e| SourceError::Unavailable(short(&e)))?;
        if r.body.len() > max {
            return Err(SourceError::Other("the answer is too large".into()));
        }
        // the reason a JSON refusal names, short and plain, so that a caller can read it (Nexus Mods'
        // NOT_DOWNLOADED_MOD) and a user may see it; an HTML page or anything else adds nothing
        let said = || reason(&r.body);
        match r.status {
            200 => Ok(r.body),
            404 => Err(SourceError::NotFound),
            401 | 403 => Err(SourceError::Unauthorized(format!(
                "answer {}{}",
                r.status,
                said()
            ))),
            429 => Err(SourceError::RateLimited(Some(60))),
            s => Err(SourceError::Unavailable(format!("answer {s}{}", said()))),
        }
    }
    pub fn json(&self, url: &str) -> Result<Value, SourceError> {
        parse(&self.send("GET", url, &[("Accept", "application/json")], "", TEXT)?)
    }
    /// `json` with the caller's own headers (a key, the application's name): a GET.
    pub fn json_with(&self, url: &str, headers: &[(&str, &str)]) -> Result<Value, SourceError> {
        let mut h = vec![("Accept", "application/json")];
        h.extend_from_slice(headers);
        parse(&self.send("GET", url, &h, "", TEXT)?)
    }
    pub fn post(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        body: &str,
    ) -> Result<Value, SourceError> {
        parse(&self.send("POST", url, headers, body, TEXT)?)
    }
    /// A page as it is; the wait for its turn ends when `stop` says so.
    pub fn text(&self, url: &str, stop: &dyn Fn() -> bool) -> Result<String, SourceError> {
        self.page(url, &[], None, true, false, stop)
    }
    /// A page as it is: a POST with a `body`. `patient`: it may wait longer for its turn; `large`: it may have many megabytes.
    pub fn page(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        body: Option<&str>,
        patient: bool,
        large: bool,
        stop: &dyn Fn() -> bool,
    ) -> Result<String, SourceError> {
        let url = self.gate(url, if patient { 12 } else { 6 }, stop)?;
        let method = if body.is_some() { "POST" } else { "GET" };
        let max = if large { LARGE } else { TEXT };
        let b = self.ask(method, url, headers, body.unwrap_or(""), max)?;
        Ok(String::from_utf8(b).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into()))
    }
    /// a picture or a video
    pub fn bytes(&self, url: &str, max: usize) -> Result<Vec<u8>, SourceError> {
        self.send("GET", url, &[], "", max)
    }
}

fn parse(b: &[u8]) -> Result<Value, SourceError> {
    serde_json::from_slice(b)
        .map_err(|e| SourceError::Other(format!("not the expected answer: {e}")))
}

/// The reason a JSON error body names (`message`, `error`, `error.message`...), as ` [words]` of at most 80 plain
/// characters; "" for a body that is not JSON or names nothing. Callers compare the status with `starts_with("answer
/// 400")`, never the whole text.
fn reason(body: &[u8]) -> String {
    let Ok(v) = serde_json::from_slice::<Value>(body) else {
        return String::new();
    };
    let plain = |s: &str| -> String {
        s.chars()
            .filter(|c| c.is_ascii_alphanumeric() || " _.:,'-".contains(*c))
            .take(80)
            .collect::<String>()
            .trim()
            .to_string()
    };
    let mut said = vec![];
    for k in [
        "message",
        "error",
        "reason",
        "code",
        "detail",
        "error_description",
    ] {
        match v.get(k) {
            Some(Value::String(s)) => said.push(plain(s)),
            Some(Value::Object(o)) => {
                if let Some(Value::String(s)) = o.get("message").or(o.get("code")) {
                    said.push(plain(s));
                }
            }
            _ => {}
        }
    }
    match said.into_iter().find(|s| !s.is_empty()) {
        Some(s) => format!(" [{s}]"),
        None => String::new(),
    }
}

fn short(e: &str) -> String {
    e.chars().take(160).collect()
}

/// A text as a part of an address.
pub fn enc(t: &str) -> String {
    url::form_urlencoded::byte_serialize(t.as_bytes()).collect()
}

#[cfg(test)]
mod reason_tests {
    #[test]
    fn a_json_refusal_names_its_reason_and_a_page_says_nothing() {
        assert_eq!(
            super::reason(br#"{"message":"TOO_SOON_AFTER_DOWNLOAD"}"#),
            " [TOO_SOON_AFTER_DOWNLOAD]"
        );
        assert_eq!(
            super::reason(br#"{"error":{"message":"bad <b>key</b>"}}"#),
            " [bad bkeyb]"
        );
        assert_eq!(
            super::reason(br#"{"status":400,"message":"invalid client"}"#),
            " [invalid client]"
        );
        assert_eq!(
            super::reason(b"<html><body>502 Bad Gateway</body></html>"),
            ""
        );
        assert_eq!(super::reason(b""), "");
        assert_eq!(super::reason(br#"{"message":""}"#), "");
    }
}
