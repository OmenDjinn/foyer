//! `lco-base`: the small functions that several crates must agree on, in one place.
//!
//! This is a **leaf crate**: it depends on no other `lco-*` crate (phase 4 spec 12.1), so `lco-state`,
//! `lco-core`, `lco-rules` and `lco-ext` can all call it without a dependency cycle.
//!
//! The signatures here are the contract the other crates build against; [`FOLD_VERSION`] says which fold a
//! stored value was made with.
//!
//! * [`mod@fold`]: one text fold for names (D44), used for duplicate checks and rule matching.
//! * [`natural`]: the natural, casefolded order behind the `LCO_NAT` collation and `sort.rs`.
//! * [`date`]: the civil date of a day count (the one copy of the calendar arithmetic).
//! * [`play`]: the one definition of "playtime unknown" (D76).
//! * [`ident`]: the identity witness: the Lutris config-name suffix and the game fingerprint (4.7).
//! * [`installed`]: where a system package put the program's own files.
//! * [`clock`]: Unix seconds now, the one clock (`now`).
//! * [`url`]: the one percent-encoder for URL pieces (`percent_encode`).
//! * [`fields`]: the plain types an extension field declaration is reduced to, so the rule registry
//!   needs no dependency on `lco-ext` (5.3).

pub mod clock;
pub mod date;
pub mod fields;
pub mod fold;
pub mod ident;
pub mod installed;
pub mod parts;
pub mod version;
pub mod natural;
pub mod play;
pub mod steam;
pub mod url;

pub use clock::now;
pub use date::civil_from_days;
pub use fields::{CustomFieldDef, CustomKind, ExtBadgeDecl, ExtFieldDecl, ExtFieldSource, SourcePriority};
pub use fold::{FOLD_VERSION, fold};
pub use ident::{LutrisFingerprint, detail_suffix, lutris_fingerprint};
pub use natural::natural_cmp;
pub use play::{LUTRIS_SOURCE, STEAM_SOURCE, is_steam, masked_for_steam, play_total_unknown};
pub use url::percent_encode;
