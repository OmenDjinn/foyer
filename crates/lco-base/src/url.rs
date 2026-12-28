//! The one percent-encoder for the URL pieces the crates build.
//! SPDX-License-Identifier: GPL-3.0-only

/// `%XX` for every byte that is not an unreserved URL character (RFC 3986 2.3:
/// letters, digits, `-`, `_`, `.`, `~`).
pub fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::percent_encode;

    #[test]
    fn unreserved_bytes_pass_and_the_rest_are_escaped() {
        assert_eq!(percent_encode("Az09-_.~"), "Az09-_.~");
        assert_eq!(percent_encode("a b/c?d=é"), "a%20b%2Fc%3Fd%3D%C3%A9");
        assert_eq!(percent_encode(""), "");
    }
}
