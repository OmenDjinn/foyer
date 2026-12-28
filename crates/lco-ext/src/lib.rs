//! Extension host for lutris-console (docs/extensions/protocol.md, API 1.0 and 1.1).
//!
//! Extensions are programs the host runs as child processes and talks to over stdin/stdout
//! with JSON-RPC 2.0, one JSON object per line. The host owns everything an extension must
//! not own: consent, secrets, the network allowlist, the cache and what to show when a source
//! is down. Launching and listing never depend on an extension.
//!
//! Module map: [`manifest`] parse and validate, [`discover`] folders and `.lcox`, [`rpc`] line
//! framing, [`supervisor`] processes and process groups, [`host`] lifecycle, backoff, crash
//! isolation, the reliable event queue and the services an extension may call, [`broker`]
//! http/exec/paths, [`paths`] where the host keeps things, [`secrets`] and [`secret_service`]
//! (the Secret Service client), [`settings`], [`consent`], [`cache`], [`media`] (downloaded
//! pictures), [`merge`], [`metadata`], [`registry`], [`scheduler`]. Protocol 1.1 (phase 4):
//! [`decls`] (fields, priorities and badges for the rule engine), [`typed`] (values by kind, the
//! write-time kind check of `field_value`), [`answers`] (which answer is still wanted).

pub mod answers;
pub mod broker;
pub mod cache;
pub mod consent;
pub mod decls;
mod digest;
pub mod discover;
pub mod game_files;
pub mod host;
pub mod manifest;
pub mod media;
pub mod merge;
pub mod metadata;
pub mod page;
pub mod paths;
pub mod registry;
pub mod rpc;
pub mod scheduler;
pub mod secret_service;
pub mod secrets;
pub mod settings;
pub mod supervisor;
pub mod typed;

pub use answers::{AnswerGate, Ticket};
pub use decls::ExtBadge;
pub use host::{CallError, ExtHost, HostConfig, HostEvent, Policy, SharedState};
pub use manifest::{Diag, Manifest, Severity};
pub use paths::HostPaths;

/// The extension API version this host speaks (sent in `initialize`). Phase 4 adds 1.1
/// (protocol.md sections 2.1 to 2.4, 9.1 and 13); 1.2 adds the kind "mods", the services
/// `host.downloads.*`, `host.nexus.*` and `host.mods.update`, and the event `downloads.done`
/// (protocol.md sections 5, 6, 7 and 13).
pub const PROTOCOL: &str = "1.3";
/// The minor of [`PROTOCOL`]: a manifest whose `protocol_min` asks for more is "needs a newer app".
pub const PROTOCOL_MINOR: u32 = 3;
/// The first app version that ships protocol 1.1. Authors set `min_host` to at least this next to
/// `protocol_min = "1.1"`, because an older app ignores `protocol_min` and enforces only
/// `min_host` (protocol.md 2.4); `lco-ext check` warns when it is missing or lower. **The lead
/// sets the value at the release that ships 1.1 (spec 8, 12.5).** Until then it is this build's
/// version, so the 1.1 example loads here; it must never be above [`HOST_VERSION`] (a test checks).
pub const PROTOCOL_1_1_MIN_HOST: &str = "0.1.0";
/// The first app version that speaks protocol 1.2 (the Nexus Mods work): what a 1.2 manifest puts in `min_host`.
pub const PROTOCOL_1_2_MIN_HOST: &str = "0.1.0";
/// The first app version that speaks protocol 1.3 (the mod manager work): what a 1.3 manifest puts in `min_host`.
pub const PROTOCOL_1_3_MIN_HOST: &str = "0.1.0";
/// The API major versions the host accepts in `extension.toml` (`api = "1"`).
pub const SUPPORTED_MAJORS: &[u32] = &[1];
/// Version of this host, reported in `initialize`.
pub const HOST_VERSION: &str = env!("CARGO_PKG_VERSION");

/// JSON-RPC and protocol error codes (protocol.md section 12).
pub mod codes {
    pub const PARSE: i64 = -32700;
    pub const INVALID_REQUEST: i64 = -32600;
    pub const METHOD_NOT_FOUND: i64 = -32601;
    pub const INVALID_PARAMS: i64 = -32602;
    pub const INTERNAL: i64 = -32603;
    pub const NOT_FOUND: i64 = -32001;
    pub const UNAUTHORIZED: i64 = -32002;
    pub const RATE_LIMITED: i64 = -32003;
    pub const UNAVAILABLE: i64 = -32004;
    pub const PERMISSION_DENIED: i64 = -32005;
    pub const CANCELLED: i64 = -32800;
}
