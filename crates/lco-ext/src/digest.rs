//! The one sha256-as-lowercase-hex helper of the crate: cache keys, consent hashes, media file
//! names and the `host.http` body hash all use it, so they stay byte-identical.

use sha2::{Digest, Sha256};

/// Lowercase hex of `bytes`, two digits per byte, no prefix.
pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// sha256 of `bytes` as lowercase hex.
pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}
