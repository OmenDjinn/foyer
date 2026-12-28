//! The way out to the pages the facts of a game come from. Only these hosts, only https, no redirects, and nothing is said
//! about who asks. SPDX-License-Identifier: GPL-3.0-only
use lco_ext::broker::{TokenBucket, Transport, WireReq};
use lco_ext::registry::SourceError;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use url::Url;

/// A host, what it may be asked per second, and how many times in a row.
const HOSTS: [(&str, f64, f64); 27] = [
    // Nexus Mods (1.31): the API and its two picture hosts
    ("api.nexusmods.com", 2.0, 6.0),
    ("staticdelivery.nexusmods.com", 4.0, 12.0),
    ("images.nexusmods.com", 4.0, 12.0),
    ("store.steampowered.com", 0.7, 12.0),
    ("api.steampowered.com", 2.0, 12.0),
    ("www.protondb.com", 1.0, 6.0),
    ("lutris.net", 1.0, 6.0),
    ("query.wikidata.org", 0.5, 4.0),
    ("raw.githubusercontent.com", 0.2, 2.0),
    ("api.igdb.com", 3.0, 4.0),
    ("id.twitch.tv", 0.2, 2.0),
    ("images.igdb.com", 6.0, 24.0),
    ("video.akamai.steamstatic.com", 2.0, 6.0),
    ("shared.akamai.steamstatic.com", 6.0, 40.0),
    ("clan.akamai.steamstatic.com", 6.0, 40.0),
    ("cdn.akamai.steamstatic.com", 6.0, 40.0),
    // the Xbox store: its catalog and its trailers
    ("displaycatalog.mp.microsoft.com", 1.0, 4.0),
    ("cdn.trailers.xboxservices.com", 2.0, 6.0),
    ("www.siliconera.com", 0.5, 12.0),
    ("gamingbolt.com", 0.5, 12.0),
    // the covers of what Spotify plays
    ("i.scdn.co", 6.0, 40.0),
    ("mosaic.scdn.co", 6.0, 40.0),
    ("image-cdn-ak.spotifycdn.com", 6.0, 40.0),
    ("image-cdn-fa.spotifycdn.com", 6.0, 40.0),
    // it asks for ten seconds between two
    ("www.gematsu.com", 0.1, 1.0),
    // the startup intros: the list once a day, their pictures and videos
    ("steamdeckrepo.com", 0.1, 2.0),
    ("cdn.steamdeckrepo.com", 4.0, 16.0),
];
const AGENT: &str = "GameInfo/1.0";
/// no answer that is text is larger
const TEXT: usize = 4 << 20;

pub struct Net {
    transport: Arc<dyn Transport>,
    gates: Mutex<HashMap<&'static str, Arc<TokenBucket>>>,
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
                && HOSTS.iter().any(|h| Some(h.0) == u.host_str())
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
        let Some(host) = HOSTS.iter().find(|h| Some(h.0) == url.host_str()) else {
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
        let url = self.gate(url, 12, stop)?;
        let b = self.ask("GET", url, &[], "", TEXT)?;
        Ok(String::from_utf8_lossy(&b).into_owned())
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
    for k in ["message", "error", "reason", "code", "detail", "error_description"] {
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
