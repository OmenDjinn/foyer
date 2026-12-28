//! The services the host brokers for an extension: `host.http`, `host.exec`, `host.paths`.
//! What goes through here is enforced (allowlists, redirects hop by hop, size and time caps,
//! rate limits, cache); what an extension does on its own is not (protocol.md section 9).

use crate::cache::{Cache, HttpEntry, hash};
use crate::codes;
use crate::manifest::Permissions;
use crate::paths::PathVars;
use crate::secrets::Redactor;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::SocketAddr;
use std::process::{Command, Stdio};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use url::Url;

pub type RpcErr = (i64, String, Option<Value>);

pub fn err(code: i64, msg: impl Into<String>) -> RpcErr {
    (code, msg.into(), None)
}

pub const DEFAULT_MAX_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_MAX_BYTES: usize = 16 * 1024 * 1024;
pub const DEFAULT_TIMEOUT_MS: u64 = 10_000;
pub const MAX_TIMEOUT_MS: u64 = 60_000;
pub const MAX_REDIRECTS: usize = 5;
pub const EXEC_CAP: usize = 4 * 1024 * 1024;
pub const STALE_IF_ERROR_MAX_AGE_S: i64 = 30 * 24 * 3600;

// ---- transport -------------------------------------------------------------------------

pub struct WireReq {
    pub method: String,
    pub url: Url,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub timeout: Duration,
    pub max_bytes: usize,
}

pub struct WireResp {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

/// One HTTP exchange, no redirects. The real one is [`UreqTransport`]; tests and `lco-ext run`
/// supply their own.
pub trait Transport: Send + Sync {
    fn send(&self, r: &WireReq) -> Result<WireResp, String>;
}

/// Real transport (rustls). With `overrides` (test mode only) a name maps to a local plain-HTTP
/// address while the allowlist still sees the real name.
pub struct UreqTransport {
    overrides: HashMap<String, SocketAddr>,
}

impl UreqTransport {
    pub fn new(overrides: HashMap<String, SocketAddr>) -> UreqTransport {
        UreqTransport { overrides }
    }
}

impl Transport for UreqTransport {
    fn send(&self, r: &WireReq) -> Result<WireResp, String> {
        let host = r.url.host_str().unwrap_or("").to_string();
        let mut url = r.url.clone();
        let mut headers = r.headers.clone();
        if let Some(addr) = self.overrides.get(&host) {
            url = Url::parse(&format!(
                "http://{addr}{}",
                &r.url[url::Position::BeforePath..]
            ))
            .map_err(|e| e.to_string())?;
            headers.retain(|(k, _)| !k.eq_ignore_ascii_case("host"));
            headers.push(("Host".into(), host.clone()));
        }
        let config = ureq::Agent::config_builder()
            .max_redirects(0)
            .http_status_as_error(false)
            .https_only(false)
            .proxy(None)
            .timeout_global(Some(r.timeout))
            .build();
        let agent: ureq::Agent = if self.overrides.contains_key(&host) {
            // test mode: a name pinned to a local address
            config.into()
        } else {
            // the real network: names that resolve to this machine or the home network are refused
            ureq::Agent::with_parts(
                config,
                ureq::unversioned::transport::DefaultConnector::default(),
                PublicOnlyResolver::default(),
            )
        };
        let mut b = ureq::http::Request::builder()
            .method(r.method.as_str())
            .uri(url.as_str());
        for (k, v) in &headers {
            b = b.header(k.as_str(), v.as_str());
        }
        let req = b.body(r.body.clone()).map_err(|e| e.to_string())?;
        let resp = agent.run(req).map_err(|e| e.to_string())?;
        let status = resp.status().as_u16();
        let hs: Vec<(String, String)> = resp
            .headers()
            .iter()
            .filter_map(|(k, v)| Some((k.as_str().to_string(), v.to_str().ok()?.to_string())))
            .collect();
        let mut body = Vec::new();
        resp.into_body()
            .into_reader()
            .take(r.max_bytes as u64 + 1)
            .read_to_end(&mut body)
            .map_err(|e| e.to_string())?;
        Ok(WireResp {
            status,
            headers: hs,
            body,
        })
    }
}

/// A link that points at this computer or the home network: `localhost`, a name without a dot,
/// or an IP number in a private range (`127.1` and `0x7f.1` are read as 127.0.0.1 by the url
/// parser, a trailing dot is dropped). Never opened for an extension.
pub fn url_is_local(url: &str) -> bool {
    let Some(host) = crate::consent::url_host(url) else {
        return true;
    };
    let h = host.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = h.parse::<std::net::IpAddr>() {
        return is_private_addr(ip);
    }
    !h.contains('.')
        || h.ends_with(".localhost")
        || h.ends_with(".local")
        || h.ends_with(".internal")
}

/// Is this address one the extension has no business reaching: this machine, the home network,
/// link-local, shared (CGNAT), multicast or unspecified?
pub fn is_private_addr(ip: std::net::IpAddr) -> bool {
    use std::net::IpAddr;
    match ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_multicast()
                || (o[0] == 100 && (64..128).contains(&o[1]))
                || o[0] == 0
                || (o[0] == 198 && (o[1] & 0xfe) == 18) // 198.18.0.0/15 benchmarking
                || (o[0] == 192 && o[1] == 0 && o[2] == 0) // 192.0.0.0/24 protocol assignments
                || (o[0] == 192 && o[1] == 0 && o[2] == 2) // documentation
                || (o[0] == 198 && o[1] == 51 && o[2] == 100)
                || (o[0] == 203 && o[1] == 0 && o[2] == 113)
                || o[0] >= 240 // 240.0.0.0/4 reserved (and 255.255.255.255)
        }
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return is_private_addr(IpAddr::V4(v4));
            }
            let seg = v6.segments();
            let v4_of = |hi: u16, lo: u16| {
                std::net::Ipv4Addr::new((hi >> 8) as u8, hi as u8, (lo >> 8) as u8, lo as u8)
            };
            // NAT64 (64:ff9b::/96) and 6to4 (2002::/16) carry an IPv4 address: judge that one;
            // IPv4-compatible (::a.b.c.d) too
            if seg[..6] == [0x64, 0xff9b, 0, 0, 0, 0] {
                return is_private_addr(IpAddr::V4(v4_of(seg[6], seg[7])));
            }
            if seg[0] == 0x2002 {
                return is_private_addr(IpAddr::V4(v4_of(seg[1], seg[2])));
            }
            if seg[..6] == [0; 6] {
                return is_private_addr(IpAddr::V4(v4_of(seg[6], seg[7])));
            }
            // local-use NAT64 (64:ff9b:1::/48), Teredo (2001::/32), documentation (2001:db8::/32)
            // and the discard prefix (100::/64) never lead to a public site
            if (seg[0] == 0x64 && seg[1] == 0xff9b && seg[2] == 1)
                || (seg[0] == 0x2001 && (seg[1] == 0 || seg[1] == 0xdb8))
                || (seg[0] == 0x100 && seg[1..4] == [0, 0, 0])
            {
                return true;
            }
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (seg[0] & 0xfe00) == 0xfc00 // unique local
                || (seg[0] & 0xffc0) == 0xfe80 // link-local
        }
    }
}

/// The system resolver, minus private addresses. A name that only resolves to private
/// addresses fails the request (a DNS answer cannot point an allowed name at the local network).
#[derive(Default)]
struct PublicOnlyResolver {
    inner: ureq::unversioned::resolver::DefaultResolver,
}

impl std::fmt::Debug for PublicOnlyResolver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PublicOnlyResolver")
    }
}

impl ureq::unversioned::resolver::Resolver for PublicOnlyResolver {
    fn resolve(
        &self,
        uri: &ureq::http::Uri,
        config: &ureq::config::Config,
        timeout: ureq::unversioned::transport::NextTimeout,
    ) -> Result<ureq::unversioned::resolver::ResolvedSocketAddrs, ureq::Error> {
        let all = self.inner.resolve(uri, config, timeout)?;
        let mut out = self.empty();
        for a in all.iter().filter(|a| !is_private_addr(a.ip())) {
            out.push(*a);
        }
        if out.is_empty() {
            return Err(ureq::Error::Io(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "the name resolves only to private or local addresses, which extensions may not reach",
            )));
        }
        Ok(out)
    }
}

// ---- rate limits -----------------------------------------------------------------------

/// Token bucket: `rate` tokens per second, `burst` at most.
pub struct TokenBucket {
    inner: Mutex<(f64, Instant)>,
    rate: f64,
    burst: f64,
}

impl TokenBucket {
    pub fn new(rate: f64, burst: f64) -> TokenBucket {
        TokenBucket {
            inner: Mutex::new((burst, Instant::now())),
            rate: rate.max(0.01),
            burst,
        }
    }
    /// Take a token, waiting up to `max_wait`. False when it would take longer.
    pub fn take(&self, max_wait: Duration) -> bool {
        self.take_unless(max_wait, &|| false) == Some(true)
    }
    /// Like `take`, but gives up at once (`None`) when `cancelled()` turns true.
    pub fn take_unless(&self, max_wait: Duration, cancelled: &dyn Fn() -> bool) -> Option<bool> {
        let deadline = Instant::now() + max_wait;
        loop {
            if cancelled() {
                return None;
            }
            let wait = {
                let mut g = self.inner.lock().unwrap();
                let now = Instant::now();
                g.0 = (g.0 + now.duration_since(g.1).as_secs_f64() * self.rate).min(self.burst);
                g.1 = now;
                if g.0 >= 1.0 {
                    g.0 -= 1.0;
                    return Some(true);
                }
                Duration::from_secs_f64((1.0 - g.0) / self.rate)
            };
            if Instant::now() + wait > deadline {
                return Some(false);
            }
            std::thread::sleep(wait.min(Duration::from_millis(100)));
        }
    }
}

/// At most N requests in flight per remote host.
#[derive(Default)]
pub struct HostGate {
    m: Mutex<HashMap<String, usize>>,
    cv: Condvar,
}

pub struct GatePermit<'a> {
    gate: &'a HostGate,
    host: String,
}

impl HostGate {
    pub fn acquire(&self, host: &str, limit: usize, max_wait: Duration) -> Option<GatePermit<'_>> {
        self.acquire_unless(host, limit, max_wait, &|| false)
    }
    /// Like `acquire`; returns `None` also when `cancelled()` turns true (checked every 25 ms).
    pub fn acquire_unless(
        &self,
        host: &str,
        limit: usize,
        max_wait: Duration,
        cancelled: &dyn Fn() -> bool,
    ) -> Option<GatePermit<'_>> {
        let deadline = Instant::now() + max_wait;
        let mut g = self.m.lock().unwrap();
        loop {
            if cancelled() {
                return None;
            }
            if *g.get(host).unwrap_or(&0) < limit {
                *g.entry(host.to_string()).or_insert(0) += 1;
                return Some(GatePermit {
                    gate: self,
                    host: host.to_string(),
                });
            }
            let left = deadline.checked_duration_since(Instant::now())?;
            g = self
                .cv
                .wait_timeout(g, left.min(Duration::from_millis(25)))
                .unwrap()
                .0;
        }
    }
}

impl Drop for GatePermit<'_> {
    fn drop(&mut self) {
        let mut g = self.gate.m.lock().unwrap();
        if let Some(n) = g.get_mut(&self.host) {
            *n = n.saturating_sub(1);
        }
        self.gate.cv.notify_all();
    }
}

// ---- the broker ------------------------------------------------------------------------

/// Settings that tests shrink.
#[derive(Clone)]
pub struct BrokerTuning {
    /// Excess calls wait up to this long for a rate-limit token or a host slot (5 s: shorter than the 10 s request timeout, so the answer is -32003 and not a host timeout).
    pub rate_wait: Duration,
}

impl Default for BrokerTuning {
    fn default() -> Self {
        BrokerTuning {
            rate_wait: Duration::from_secs(5),
        }
    }
}

pub struct Broker {
    pub ext_id: String,
    pub ext_version: String,
    pub perms: Permissions,
    pub cache: Arc<Cache>,
    pub transport: Arc<dyn Transport>,
    pub bucket: TokenBucket,
    pub gate: HostGate,
    pub redactor: Arc<Redactor>,
    pub vars: PathVars,
    pub data_dir: std::path::PathBuf,
    pub tuning: BrokerTuning,
    pub app_version: String,
    /// Process groups of the `host.exec` children running now, so the host can end them when it
    /// stops the extension.
    pub children: std::sync::Mutex<std::collections::HashSet<i32>>,
    /// Set (under the `children` lock) when the extension is being stopped: `host.exec` then
    /// refuses to start, so a child cannot be born after `kill_children` and live to its timeout.
    pub stopping: std::sync::atomic::AtomicBool,
    /// Folder of the startup sweep's pid files. Each running exec child gets
    /// `<id>.exec.<pgid>` there, so a killed host's grandchildren are found at the next start.
    pub pid_dir: Option<std::path::PathBuf>,
}

/// After a program exits, its pipes get this long to close before the group is killed (a daemon
/// that kept them open).
const PIPE_GRACE: Duration = Duration::from_millis(500);

/// Does `host` match an allowlist entry (exact name, or `*.suffix` for any subdomain)?
pub fn host_allowed(allow: &[String], host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    allow.iter().any(|a| {
        let a = a.to_ascii_lowercase();
        match a.strip_prefix("*.") {
            Some(suffix) => host.len() > suffix.len() + 1 && host.ends_with(&format!(".{suffix}")),
            None => host == a,
        }
    })
}

fn now() -> i64 {
    lco_state::now()
}

impl Broker {
    /// Kill every `host.exec` child group still running (the extension is being stopped).
    pub fn kill_children(&self) {
        let pgids: Vec<i32> = {
            let mut c = self.children.lock().unwrap();
            self.stopping
                .store(true, std::sync::atomic::Ordering::SeqCst);
            c.drain().collect()
        };
        for g in pgids {
            let _ = nix::sys::signal::killpg(
                nix::unistd::Pid::from_raw(g),
                nix::sys::signal::Signal::SIGKILL,
            );
        }
    }

    fn check_url(&self, u: &Url) -> Result<(), RpcErr> {
        if u.scheme() != "https" {
            return Err(err(
                codes::PERMISSION_DENIED,
                "only https: URLs are allowed",
            ));
        }
        if !u.username().is_empty() || u.password().is_some() {
            return Err(err(
                codes::PERMISSION_DENIED,
                "URLs with a user name or password are not allowed",
            ));
        }
        if !matches!(u.host(), Some(url::Host::Domain(_))) {
            return Err(err(
                codes::PERMISSION_DENIED,
                "addresses (IP numbers) are not allowed, only names from the network list",
            ));
        }
        // a site on its web ports only: no ssh, mail or database port on an allowed name
        if let Some(port) = u.port()
            && !matches!(port, 443 | 8443)
        {
            return Err(err(
                codes::PERMISSION_DENIED,
                format!("port {port} is not allowed: extensions may use ports 443 and 8443"),
            ));
        }
        let host = u.host_str().unwrap_or("");
        if self.perms.network.is_empty() {
            return Err(err(
                codes::PERMISSION_DENIED,
                "this extension has no network permission",
            ));
        }
        if !host_allowed(&self.perms.network, host) {
            return Err(err(
                codes::PERMISSION_DENIED,
                format!("{host} is not in this extension's network list"),
            ));
        }
        Ok(())
    }

    /// `host.http`.
    pub fn http(&self, p: &Value) -> Result<Value, RpcErr> {
        self.http_cx(p, &|| false)
    }

    /// `host.http` for a request that may be cancelled: `cancelled()` is true once the request
    /// the call belongs to (its `ctx`) was cancelled or timed out. The call then stops waiting
    /// for the rate limiter and the per-host gate and answers `cancelled`, so dead work does not
    /// hold slots. A request already on the wire cannot be aborted; it ends at its own timeout.
    pub fn http_cx(&self, p: &Value, cancelled: &dyn Fn() -> bool) -> Result<Value, RpcErr> {
        if cancelled() {
            return Err(err(codes::CANCELLED, "cancelled"));
        }
        if self.perms.network.is_empty() {
            return Err(err(
                codes::PERMISSION_DENIED,
                "this extension has no network permission",
            ));
        }
        let url_s = p
            .get("url")
            .and_then(|v| v.as_str())
            .ok_or_else(|| err(codes::INVALID_PARAMS, "url is required"))?;
        let mut url =
            Url::parse(url_s).map_err(|e| err(codes::INVALID_PARAMS, format!("bad url: {e}")))?;
        self.check_url(&url)?;
        let method = p
            .get("method")
            .and_then(|v| v.as_str())
            .unwrap_or("GET")
            .to_ascii_uppercase();
        if !["GET", "POST", "PUT", "DELETE", "HEAD", "PATCH"].contains(&method.as_str()) {
            return Err(err(codes::INVALID_PARAMS, "unsupported method"));
        }
        let timeout_ms = p
            .get("timeout_ms")
            .and_then(|v| v.as_u64())
            .unwrap_or(DEFAULT_TIMEOUT_MS)
            .min(MAX_TIMEOUT_MS);
        let max_bytes = (p
            .get("max_bytes")
            .and_then(|v| v.as_u64())
            .unwrap_or(DEFAULT_MAX_BYTES as u64) as usize)
            .min(MAX_MAX_BYTES);
        let mut headers: Vec<(String, String)> = vec![];
        let mut has_ua = false;
        if let Some(h) = p.get("headers").and_then(|v| v.as_object()) {
            for (k, v) in h {
                let Some(v) = v.as_str() else { continue };
                if k.eq_ignore_ascii_case("host")
                    || k.eq_ignore_ascii_case("content-length")
                    || k.eq_ignore_ascii_case("cookie")
                {
                    continue;
                }
                has_ua |= k.eq_ignore_ascii_case("user-agent");
                headers.push((k.clone(), v.to_string()));
            }
        }
        if !has_ua {
            headers.push((
                "User-Agent".into(),
                format!(
                    "Foyer/{} ({}/{})",
                    self.app_version, self.ext_id, self.ext_version
                ),
            ));
        }
        let body: Vec<u8> = if let Some(b) = p.get("body_b64").and_then(|v| v.as_str()) {
            b64_decode(b).ok_or_else(|| err(codes::INVALID_PARAMS, "body_b64 is not base64"))?
        } else {
            p.get("body")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .as_bytes()
                .to_vec()
        };
        let cache_opt = p.get("cache").and_then(|c| c.as_object());
        let use_cache = cache_opt.is_some() && method == "GET";
        // the extension picks the ttl, the host keeps it between 1 s and 30 days
        let ttl = cache_opt
            .and_then(|c| c.get("ttl_s"))
            .and_then(|v| v.as_i64())
            .unwrap_or(3600)
            .clamp(crate::cache::TTL_MIN_S, crate::cache::HTTP_TTL_MAX_S);
        let stale_if_error = cache_opt
            .and_then(|c| c.get("stale_if_error"))
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        // the cache key covers the URL and the headers that change the answer
        let mut hk: Vec<String> = headers
            .iter()
            .filter(|(k, _)| !k.eq_ignore_ascii_case("user-agent"))
            .map(|(k, v)| format!("{}:{v}", k.to_ascii_lowercase()))
            .collect();
        hk.sort();
        // the body is part of the key (a GET that carries one is a different question), and a
        // saved answer larger than this caller's max_bytes is a miss, not a long answer
        let body_hash: String = if body.is_empty() {
            String::new()
        } else {
            crate::digest::sha256_hex(&body)
        };
        // a request with no body keeps the key it always had
        let hk_joined = hk.join("\n");
        let mut key_parts: Vec<&str> = vec![&method, url.as_str(), &hk_joined];
        if !body_hash.is_empty() {
            key_parts.push(&body_hash);
        }
        let key = hash(&key_parts);
        if use_cache
            && let Some(e) = self.cache.http_get(&self.ext_id, &key)
            && e.expires_at > now()
            && e.body.len() <= max_bytes
        {
            return Ok(entry_to_result(&e, true, false));
        }

        let result = self.fetch_with_redirects(
            &method,
            &mut url,
            &headers,
            &body,
            Duration::from_millis(timeout_ms),
            max_bytes,
            cancelled,
        );
        let fail_soft = |reason: String| -> Result<Value, RpcErr> {
            if use_cache
                && stale_if_error
                && let Some(e) = self.cache.http_get(&self.ext_id, &key)
                && now() - e.fetched_at <= STALE_IF_ERROR_MAX_AGE_S
                && e.body.len() <= max_bytes
            {
                // the caller (the metadata service) learns that what it builds now rests on an old copy
                self.cache.note_stale_http(&self.ext_id);
                return Ok(entry_to_result(&e, true, true));
            }
            Err((codes::UNAVAILABLE, reason, None))
        };
        match result {
            Err(Hop::Denied(m)) => Err(err(codes::PERMISSION_DENIED, m)),
            Err(Hop::TooLarge) => Err(err(
                codes::INVALID_PARAMS,
                "the response is larger than max_bytes",
            )),
            Err(Hop::RateLimited) => Err((
                codes::RATE_LIMITED,
                "rate limited".into(),
                Some(json!({"retry_after_s": 1})),
            )),
            Err(Hop::Cancelled) => Err(err(codes::CANCELLED, "cancelled")),
            Err(Hop::Net(m)) => fail_soft(self.redactor.scrub(&m)),
            Ok(resp) if resp.status >= 500 => fail_soft(format!("server answered {}", resp.status)),
            Ok(resp) => {
                let hdrs: serde_json::Map<String, Value> = resp
                    .headers
                    .iter()
                    .map(|(k, v)| (k.to_ascii_lowercase(), Value::String(v.clone())))
                    .collect();
                let entry = HttpEntry {
                    status: resp.status,
                    headers: Value::Object(hdrs).to_string(),
                    body: resp.body,
                    fetched_at: now(),
                    expires_at: now().saturating_add(ttl),
                };
                if use_cache {
                    // only a 2xx with a body is stored; the call below returns what the server said
                    self.cache.http_put(&self.ext_id, &key, &entry);
                }
                Ok(entry_to_result(&entry, false, false))
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn fetch_with_redirects(
        &self,
        method: &str,
        url: &mut Url,
        headers: &[(String, String)],
        body: &[u8],
        timeout: Duration,
        max_bytes: usize,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<WireResp, Hop> {
        let started = Instant::now();
        let mut method = method.to_string();
        let mut body = body.to_vec();
        let mut hdrs: Vec<(String, String)> = headers.to_vec();
        for hop in 0..=MAX_REDIRECTS {
            self.check_url(url).map_err(|e| Hop::Denied(e.1))?;
            let host = url.host_str().unwrap_or("").to_string();
            match self.bucket.take_unless(self.tuning.rate_wait, cancelled) {
                Some(true) => {}
                Some(false) => return Err(Hop::RateLimited),
                None => return Err(Hop::Cancelled),
            }
            let permit = self
                .gate
                .acquire_unless(&host, 2, self.tuning.rate_wait, cancelled)
                .ok_or_else(|| {
                    if cancelled() {
                        Hop::Cancelled
                    } else {
                        Hop::RateLimited
                    }
                })?;
            let left = timeout
                .checked_sub(started.elapsed())
                .ok_or_else(|| Hop::Net("request timed out".into()))?;
            let resp = self
                .transport
                .send(&WireReq {
                    method: method.clone(),
                    url: url.clone(),
                    headers: hdrs.clone(),
                    body: body.clone(),
                    timeout: left,
                    max_bytes,
                })
                .map_err(Hop::Net)?;
            drop(permit);
            if resp.body.len() > max_bytes {
                return Err(Hop::TooLarge);
            }
            if (300..400).contains(&resp.status)
                && resp.status != 304
                && let Some(loc) = resp
                    .headers
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case("location"))
                    .map(|(_, v)| v.clone())
            {
                if hop == MAX_REDIRECTS {
                    return Err(Hop::Net("too many redirects".into()));
                }
                let next = url
                    .join(&loc)
                    .map_err(|_| Hop::Net("bad redirect location".into()))?;
                // every hop is checked before it is followed
                self.check_url(&next)
                    .map_err(|e| Hop::Denied(format!("redirect refused: {}", e.1)))?;
                if (301..=303).contains(&resp.status) && method != "HEAD" {
                    method = "GET".into();
                    body.clear();
                }
                // credentials stay with the origin they were meant for
                if (next.scheme(), next.host_str(), next.port_or_known_default())
                    != (url.scheme(), url.host_str(), url.port_or_known_default())
                {
                    hdrs.retain(|(k, _)| is_cross_origin_safe_header(k));
                }
                *url = next;
                continue;
            }
            return Ok(resp);
        }
        Err(Hop::Net("too many redirects".into()))
    }

    /// Download a file for the host itself (media): GET over https, the same allowlist, redirects,
    /// rate limit and size cap as `host.http`, but with the caller's `max_bytes` (no 16 MiB ceiling).
    pub fn download(
        &self,
        url: &str,
        max_bytes: usize,
        timeout: Duration,
    ) -> Result<Vec<u8>, RpcErr> {
        let mut u =
            Url::parse(url).map_err(|e| err(codes::INVALID_PARAMS, format!("bad url: {e}")))?;
        self.check_url(&u)?;
        let headers = vec![(
            "User-Agent".to_string(),
            format!(
                "Foyer/{} ({}/{})",
                self.app_version, self.ext_id, self.ext_version
            ),
        )];
        match self.fetch_with_redirects("GET", &mut u, &headers, &[], timeout, max_bytes, &|| false)
        {
            Ok(r) if (200..300).contains(&r.status) && !r.body.is_empty() => Ok(r.body),
            Ok(r) => Err((
                codes::NOT_FOUND,
                format!("the server answered {}", r.status),
                None,
            )),
            Err(Hop::Denied(m)) => Err(err(codes::PERMISSION_DENIED, m)),
            Err(Hop::TooLarge) => Err(err(
                codes::INVALID_PARAMS,
                "the file is larger than the limit for its role",
            )),
            Err(Hop::RateLimited) => Err((codes::RATE_LIMITED, "rate limited".into(), None)),
            Err(Hop::Cancelled) => Err(err(codes::CANCELLED, "cancelled")),
            Err(Hop::Net(m)) => Err((codes::UNAVAILABLE, self.redactor.scrub(&m), None)),
        }
    }

    /// `host.exec`. `argv[0]` must equal a `spawn` entry by basename; never a shell.
    pub fn exec(&self, p: &Value) -> Result<Value, RpcErr> {
        self.exec_cx(p, &|| false)
    }

    /// `host.exec` for a request that may be cancelled: when `cancelled()` turns true the child's
    /// process group is killed and the call answers `cancelled`.
    pub fn exec_cx(&self, p: &Value, cancelled: &dyn Fn() -> bool) -> Result<Value, RpcErr> {
        if cancelled() {
            return Err(err(codes::CANCELLED, "cancelled"));
        }
        if self.stopping.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(err(codes::UNAVAILABLE, "the extension is stopping"));
        }
        if self.perms.spawn.is_empty() {
            return Err(err(
                codes::PERMISSION_DENIED,
                "this extension has no spawn permission",
            ));
        }
        let argv: Vec<String> = p
            .get("argv")
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();
        let Some(first) = argv.first() else {
            return Err(err(codes::INVALID_PARAMS, "argv is required"));
        };
        let base = first.rsplit('/').next().unwrap_or(first);
        if !self
            .perms
            .spawn
            .iter()
            .any(|s| s.rsplit('/').next().unwrap_or(s) == base)
        {
            return Err(err(
                codes::PERMISSION_DENIED,
                format!("{base} is not in this extension's spawn list"),
            ));
        }
        // resolved on the host's PATH, never relative to anything the extension controls
        let prog = crate::manifest::which(base)
            .ok_or_else(|| err(codes::UNAVAILABLE, format!("{base} is not installed")))?;
        if let Some(bad) = guard_options(&argv) {
            return Err(err(codes::INVALID_PARAMS, bad));
        }
        let cwd = match p.get("cwd").and_then(|v| v.as_str()) {
            Some(c) => {
                let path = std::path::Path::new(c);
                let roots: Vec<String> = self
                    .perms
                    .fs_read
                    .iter()
                    .chain(self.perms.fs_write.iter())
                    .cloned()
                    .chain(std::iter::once(
                        self.data_dir.to_string_lossy().into_owned(),
                    ))
                    .collect();
                if !self.vars.inside(&roots, path) {
                    return Err(err(
                        codes::PERMISSION_DENIED,
                        "cwd must be inside a folder this extension may read or write",
                    ));
                }
                path.to_path_buf()
            }
            None => self.data_dir.clone(),
        };
        let timeout = Duration::from_secs(
            p.get("timeout_s")
                .and_then(|v| v.as_u64())
                .unwrap_or(30)
                .clamp(1, 300),
        );
        let mut cmd = Command::new(prog);
        cmd.args(&argv[1..]).current_dir(&cwd).env_clear();
        for k in ["PATH", "HOME", "LANG"] {
            if let Ok(v) = std::env::var(k) {
                cmd.env(k, v);
            }
        }
        if let Some(e) = p.get("env").and_then(|v| v.as_object()) {
            for (k, v) in e {
                if !env_key_allowed(k) {
                    return Err(err(
                        codes::INVALID_PARAMS,
                        format!(
                            "env name {k} is not allowed (only LANG, LANGUAGE, LC_*, TZ, NO_COLOR and WINE* names)"
                        ),
                    ));
                }
                let Some(v) = v.as_str() else {
                    return Err(err(
                        codes::INVALID_PARAMS,
                        format!("env value of {k} must be a string"),
                    ));
                };
                if v.contains('\0') {
                    return Err(err(codes::INVALID_PARAMS, "env values cannot contain NUL"));
                }
                cmd.env(k, v);
            }
        }
        let stdin_data = p
            .get("stdin")
            .and_then(|v| v.as_str())
            .map(|s| s.as_bytes().to_vec());
        cmd.stdin(if stdin_data.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        });
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
        // SAFETY: setsid between fork and exec; own group so a timeout kills everything it started.
        unsafe {
            use std::os::unix::process::CommandExt;
            cmd.pre_exec(|| {
                libc::setsid();
                // the child must not outlive the host
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                Ok(())
            });
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| err(codes::UNAVAILABLE, format!("cannot run {base}: {e}")))?;
        let pgid = child.id() as i32;
        {
            let mut c = self.children.lock().unwrap();
            if self.stopping.load(std::sync::atomic::Ordering::SeqCst) {
                // a stop began between the check above and the spawn
                drop(c);
                let _ = nix::sys::signal::killpg(
                    nix::unistd::Pid::from_raw(pgid),
                    nix::sys::signal::Signal::SIGKILL,
                );
                let _ = child.wait();
                return Err(err(codes::UNAVAILABLE, "the extension is stopping"));
            }
            c.insert(pgid);
        }
        let exec_pid_file = self.pid_dir.as_ref().map(|d| {
            let f = d.join(format!("{}.exec.{pgid}", self.ext_id));
            let _ = std::fs::create_dir_all(d);
            let start = crate::supervisor::proc_starttime(pgid).unwrap_or(0);
            let _ = std::fs::write(&f, format!("{pgid} {start}\n"));
            f
        });
        if let (Some(data), Some(mut si)) = (stdin_data, child.stdin.take()) {
            std::thread::spawn(move || {
                let _ = si.write_all(&data);
            });
        }
        let mut so = child.stdout.take().unwrap();
        let mut se = child.stderr.take().unwrap();
        let out_buf: Capped = Default::default();
        let err_buf: Capped = Default::default();
        let t_out = {
            let b = out_buf.clone();
            std::thread::spawn(move || read_capped(&mut so, &b))
        };
        let t_err = {
            let b = err_buf.clone();
            std::thread::spawn(move || read_capped(&mut se, &b))
        };
        let kill_group = || {
            let _ = nix::sys::signal::killpg(
                nix::unistd::Pid::from_raw(pgid),
                nix::sys::signal::Signal::SIGKILL,
            );
        };
        let end = Instant::now() + timeout;
        let mut timed_out = false;
        let mut was_cancelled = false;
        let code = loop {
            match child.try_wait() {
                Ok(Some(s)) => break s.code().unwrap_or(-1),
                Ok(None) if cancelled() => {
                    was_cancelled = true;
                    kill_group();
                    let _ = child.wait();
                    break -1;
                }
                Ok(None) if Instant::now() >= end => {
                    timed_out = true;
                    kill_group();
                    let _ = child.wait();
                    break -1;
                }
                // killed by `kill_children` (the extension was stopped)
                Ok(None) if !self.children.lock().unwrap().contains(&pgid) => {
                    kill_group();
                    let _ = child.wait();
                    break -1;
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(5)),
                Err(_) => break -1,
            }
        };
        // The program is gone. What it started on its own (a launcher's game) keeps running; the
        // group is killed only when something still holds our pipes after a short grace, so the
        // call cannot hang on a daemon.
        let grace_end = Instant::now() + PIPE_GRACE;
        while !(t_out.is_finished() && t_err.is_finished()) && Instant::now() < grace_end {
            std::thread::sleep(Duration::from_millis(5));
        }
        if !(t_out.is_finished() && t_err.is_finished()) {
            kill_group();
            // A daemon that left the group (setsid) may still hold the pipes: wait a little
            // more, then answer with what was read. The reader threads end when the pipes close.
            let end = Instant::now() + PIPE_GRACE;
            while !(t_out.is_finished() && t_err.is_finished()) && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        self.children.lock().unwrap().remove(&pgid);
        if let Some(f) = &exec_pid_file {
            let _ = std::fs::remove_file(f);
        }
        let (out, o_trunc) = take_capped(&out_buf);
        let (er, e_trunc) = take_capped(&err_buf);
        if was_cancelled {
            return Err(err(codes::CANCELLED, "cancelled"));
        }
        if timed_out {
            return Err((
                codes::UNAVAILABLE,
                format!("{base} timed out after {} s", timeout.as_secs()),
                None,
            ));
        }
        Ok(json!({
            "code": code,
            "stdout": self.redactor.scrub(&String::from_utf8_lossy(&out)),
            "stderr": self.redactor.scrub(&String::from_utf8_lossy(&er)),
            "truncated": o_trunc || e_trunc,
        }))
    }
}

/// Option-injection guard: in a call like `ludusavi backup --path X`, a value that came from
/// outside must not be able to start with `-` and be read as an option. The extension passes
/// the whole argv, so the rule is: after a bare `--` anything goes; before it, an argument
/// that is not the first one and looks like a short or long option must be a known flag shape
/// (`-a`, `--long`, `--long=value`, `-abc`), never contain a NUL or newline.
pub fn guard_options(argv: &[String]) -> Option<String> {
    for a in argv {
        if a.contains('\0') {
            return Some("arguments cannot contain NUL".into());
        }
    }
    let mut after_dd = false;
    for (i, a) in argv.iter().enumerate().skip(1) {
        if after_dd {
            continue;
        }
        if a == "--" {
            after_dd = true;
            continue;
        }
        if let Some(rest) = a.strip_prefix('-') {
            if rest.is_empty() || rest == "-" {
                continue;
            }
            let body = rest.strip_prefix('-').unwrap_or(rest);
            let name = body.split('=').next().unwrap_or("");
            let shape_ok = !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
            // a flag whose name has spaces, quotes, slashes or the like is not a flag but data
            if !shape_ok || a.contains('\n') {
                return Some(format!(
                    "argument {i} starts with '-' but is not a plain option; put data after a bare --"
                ));
            }
        }
    }
    None
}

/// What a reader thread has read so far (and whether the cap cut it), shared with the caller so
/// the caller can answer without joining a thread that a daemon keeps blocked.
type Capped = Arc<std::sync::Mutex<(Vec<u8>, bool)>>;

fn take_capped(b: &Capped) -> (Vec<u8>, bool) {
    std::mem::take(&mut *b.lock().unwrap())
}

fn read_capped<R: Read>(r: &mut R, into: &Capped) {
    let mut buf = [0u8; 8192];
    loop {
        match r.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                let mut g = into.lock().unwrap();
                let (out, truncated) = &mut *g;
                if out.len() + n > EXEC_CAP {
                    out.extend_from_slice(&buf[..EXEC_CAP - out.len()]);
                    *truncated = true;
                    // keep draining so the child does not block, but drop the data
                } else if !*truncated {
                    out.extend_from_slice(&buf[..n]);
                }
            }
        }
    }
}

enum Hop {
    Denied(String),
    TooLarge,
    RateLimited,
    Cancelled,
    Net(String),
}

fn entry_to_result(e: &HttpEntry, from_cache: bool, stale: bool) -> Value {
    let headers: Value = serde_json::from_str(&e.headers).unwrap_or(json!({}));
    let mut r = json!({"status": e.status, "headers": headers, "from_cache": from_cache, "stale": stale,
        "fetched_at": e.fetched_at, "age_s": (now() - e.fetched_at).max(0)});
    match std::str::from_utf8(&e.body) {
        Ok(s) => r["body"] = Value::String(s.to_string()),
        Err(_) => {
            r["body"] = Value::String(String::new());
            r["body_b64"] = Value::String(b64_encode(&e.body));
        }
    }
    r
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn b64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        out.push(B64[(n >> 18) as usize & 63] as char);
        out.push(B64[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 {
            B64[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if c.len() > 2 {
            B64[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

pub fn b64_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut buf = 0u32;
    let mut bits = 0;
    for ch in s.bytes().filter(|b| *b != b'=' && !b.is_ascii_whitespace()) {
        let v = B64.iter().position(|&b| b == ch)? as u32;
        buf = buf << 6 | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
            buf &= (1 << bits) - 1;
        }
    }
    Some(out)
}

/// `host.paths`: only names the host knows come back; others are left out (never made up).
pub fn paths_result(known: &HashMap<String, Vec<String>>, names: &[String]) -> Value {
    let mut m = serde_json::Map::new();
    for n in names {
        if let Some(v) = known.get(n) {
            m.insert(
                n.clone(),
                if v.len() == 1 {
                    Value::String(v[0].clone())
                } else {
                    Value::Array(v.iter().cloned().map(Value::String).collect())
                },
            );
        }
    }
    Value::Object(m)
}

/// Headers that may follow a redirect to another origin (scheme, host, port): a short allowlist
/// of plain ones. Every other header could carry a credential under a name nobody guessed
/// (`Ocp-Apim-Subscription-Key`), so it is dropped for the next hop.
fn is_cross_origin_safe_header(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "accept" | "accept-language" | "user-agent" | "content-type"
    )
}

/// Variables an extension may set for a program it spawns (an allowlist: anything else is an
/// error, not dropped silently). The ones that change which code runs stay out, also inside
/// the WINE* family.
fn env_key_allowed(k: &str) -> bool {
    if k.is_empty() || !k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return false;
    }
    if matches!(k, "WINELOADER" | "WINEDLLPATH" | "WINESERVER" | "WINEPATH") {
        return false;
    }
    k.starts_with("LC_")
        || k.starts_with("WINE")
        || matches!(k, "LANG" | "LANGUAGE" | "TZ" | "NO_COLOR")
}

#[cfg(test)]
mod env_tests {
    use super::env_key_allowed;
    #[test]
    fn only_the_allowlist_passes() {
        for k in [
            "LANG",
            "LC_ALL",
            "WINEPREFIX",
            "WINEDEBUG",
            "TZ",
            "NO_COLOR",
        ] {
            assert!(env_key_allowed(k), "{k}");
        }
        for k in [
            "LD_AUDIT",
            "LD_PRELOAD",
            "PATH",
            "PYTHONPATH",
            "BASH_ENV",
            "GCONV_PATH",
            "HOME",
            "WINELOADER",
            "WINEDLLPATH",
            "FOO",
            "",
            "A=B",
            "LANG ",
        ] {
            assert!(!env_key_allowed(k), "{k}");
        }
    }
}

#[cfg(test)]
mod exec_stop_tests {
    use super::*;

    fn broker(dir: &std::path::Path) -> Broker {
        let perms = Permissions {
            spawn: vec!["sleep".into()],
            ..Default::default()
        };
        Broker {
            ext_id: "t.stop".into(),
            ext_version: "1".into(),
            perms,
            cache: Arc::new(Cache::open_memory().unwrap()),
            transport: Arc::new(UreqTransport::new(HashMap::new())),
            bucket: TokenBucket::new(10.0, 3.0),
            gate: Default::default(),
            redactor: Default::default(),
            vars: PathVars::from_env(&HashMap::new()),
            data_dir: dir.to_path_buf(),
            tuning: BrokerTuning {
                rate_wait: Duration::from_secs(1),
            },
            app_version: "0".into(),
            children: Default::default(),
            stopping: Default::default(),
            pid_dir: Some(dir.join("pids")),
        }
    }

    /// r11-EP-5, r11-EH-16: once the extension is stopping, no new child may start (it would
    /// outlive the stop until its timeout).
    #[test]
    fn exec_refuses_to_start_a_child_once_the_extension_is_stopping() {
        let d = tempfile::tempdir().unwrap();
        let b = broker(d.path());
        b.kill_children();
        let e = b
            .exec(&json!({"argv": ["sleep", "30"], "timeout_s": 60}))
            .unwrap_err();
        assert_eq!(e.0, codes::UNAVAILABLE, "{e:?}");
        assert!(e.1.contains("stopping"), "{e:?}");
        assert!(b.children.lock().unwrap().is_empty());
        let left = std::fs::read_dir(d.path().join("pids"))
            .map(|r| r.count())
            .unwrap_or(0);
        assert_eq!(left, 0, "no pid file for a child that never started");
    }
}
