//! Media files: downloaded through the extension's network list (or read from a folder it may
//! read), checked, and stored by SHA-256 under `cache/media/`. The host never shows an image it
//! could not decode and never substitutes another game's art (protocol.md 8.3).

use crate::cache::Cache;
use crate::paths::PathVars;
use serde::Serialize;
use serde_json::Value;
use std::io::Cursor;
use std::path::{Path, PathBuf};

pub const IMAGE_MAX_BYTES: usize = 10 * 1024 * 1024;
pub const IMAGE_MAX_DIM: u32 = 8192;
pub const TRAILER_MAX_BYTES: usize = 200 * 1024 * 1024;
pub const MANUAL_MAX_BYTES: usize = 100 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct MediaFile {
    pub sha256: String,
    pub path: PathBuf,
    pub mime: String,
    pub bytes: usize,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

/// Size limit per role.
pub fn max_bytes(role: &str) -> usize {
    match role {
        "trailer" | "snap" => TRAILER_MAX_BYTES,
        "manual" => MANUAL_MAX_BYTES,
        _ => IMAGE_MAX_BYTES,
    }
}

fn is_image_role(role: &str) -> bool {
    !matches!(role, "trailer" | "snap" | "manual")
}

/// Content type from the first bytes (the server's header and the file name are not trusted).
pub fn sniff(b: &[u8]) -> Option<(&'static str, &'static str)> {
    if b.starts_with(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]) {
        Some(("image/png", "png"))
    } else if b.starts_with(&[0xff, 0xd8, 0xff]) {
        Some(("image/jpeg", "jpg"))
    } else if b.len() > 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some(("image/webp", "webp"))
    } else if b.starts_with(b"%PDF-") {
        Some(("application/pdf", "pdf"))
    } else if b.len() > 12 && &b[4..8] == b"ftyp" {
        Some(("video/mp4", "mp4"))
    } else if b.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) {
        Some(("video/webm", "webm"))
    } else {
        None
    }
}

/// What a checked file is: mime, extension, width, height.
pub type Checked = (&'static str, &'static str, Option<u32>, Option<u32>);

/// Check bytes for a role: right kind of file, decodable, within the size limits.
pub fn validate(role: &str, bytes: &[u8]) -> Result<Checked, String> {
    if bytes.is_empty() {
        return Err("the file is empty".into());
    }
    if bytes.len() > max_bytes(role) {
        return Err(format!("the file is larger than the {} limit", role));
    }
    if bytes.starts_with(b"#EXTM3U") {
        return Err(
            "streaming playlists (HLS) are not supported; the trailer must be an mp4 or webm file"
                .into(),
        );
    }
    let (mime, ext) =
        sniff(bytes).ok_or("the file is not an image, video or document the app knows")?;
    if is_image_role(role) {
        if !mime.starts_with("image/") {
            return Err(format!("a {role} must be an image, this is {mime}"));
        }
        let reader = image::ImageReader::new(Cursor::new(bytes))
            .with_guessed_format()
            .map_err(|e| e.to_string())?;
        let (w, h) = reader
            .into_dimensions()
            .map_err(|e| format!("cannot read the image: {e}"))?;
        if w > IMAGE_MAX_DIM || h > IMAGE_MAX_DIM || w == 0 || h == 0 {
            return Err(format!(
                "the image is {w}x{h}; the limit is {IMAGE_MAX_DIM} pixels a side"
            ));
        }
        // a full decode proves it can be shown (done here, off the UI thread)
        image::load_from_memory(bytes).map_err(|e| format!("the image does not decode: {e}"))?;
        Ok((mime, ext, Some(w), Some(h)))
    } else if role == "manual" {
        if mime != "application/pdf" {
            return Err(format!("a manual must be a PDF, this is {mime}"));
        }
        Ok((mime, ext, None, None))
    } else {
        if !matches!(mime, "video/mp4" | "video/webm") {
            return Err(format!("a {role} must be a video, this is {mime}"));
        }
        match mime {
            "video/mp4" => probe_mp4(bytes)?,
            _ => probe_webm(bytes)?,
        }
        Ok((mime, ext, None, None))
    }
}

/// Walk the top-level boxes of an mp4: `ftyp` first, every box inside the file, no bytes left
/// over, and a `moov` box. A download cut short fails here and is never kept.
pub fn probe_mp4(b: &[u8]) -> Result<(), String> {
    let bad = |m: &str| Err(format!("the video is not a complete mp4 file ({m})"));
    let mut off = 0usize;
    let (mut first, mut moov, mut boxes) = (true, false, 0);
    while off < b.len() {
        boxes += 1;
        if boxes > 10_000 {
            return bad("too many boxes");
        }
        if off + 8 > b.len() {
            return bad("cut off inside a box header");
        }
        let size32 = u32::from_be_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]]) as usize;
        let kind = &b[off + 4..off + 8];
        let size = match size32 {
            0 => b.len() - off, // runs to the end of the file
            1 => {
                if off + 16 > b.len() {
                    return bad("cut off inside a box header");
                }
                let mut a = [0u8; 8];
                a.copy_from_slice(&b[off + 8..off + 16]);
                u64::from_be_bytes(a).min(usize::MAX as u64) as usize
            }
            n => n,
        };
        if size < 8 || off.saturating_add(size) > b.len() {
            return bad("a box is longer than the file");
        }
        if first && kind != b"ftyp" {
            return bad("no ftyp box first");
        }
        first = false;
        if kind == b"moov" {
            moov = true;
        }
        off += size;
    }
    if !moov {
        return bad("no moov box");
    }
    Ok(())
}

/// Read one EBML variable-length number at `off`. With `keep_marker` the length bits stay in
/// the value (an element id); without, they are removed (a size). Returns (value, bytes used,
/// "all value bits set", which a size uses for "unknown").
fn ebml_vint(b: &[u8], off: usize, keep_marker: bool) -> Option<(u64, usize, bool)> {
    let first = *b.get(off)?;
    let len = first.leading_zeros() as usize + 1;
    if len > 8 || off + len > b.len() {
        return None;
    }
    let mask = (1u64 << (8 - len)) - 1;
    let mut v = if keep_marker {
        first as u64
    } else {
        first as u64 & mask
    };
    let mut ones = (first as u64 & mask) == mask;
    for i in 1..len {
        v = (v << 8) | b[off + i] as u64;
        ones &= b[off + i] == 0xff;
    }
    Some((v, len, ones))
}

/// Check a webm file: an EBML header with doctype webm or matroska, then a Segment whose
/// declared size (unless unknown) fits in the file and that holds Tracks within the first MiB.
pub fn probe_webm(b: &[u8]) -> Result<(), String> {
    let bad = |m: &str| Err(format!("the video is not a complete webm file ({m})"));
    let Some((hsize, l, _)) = ebml_vint(b, 4, false) else {
        return bad("no EBML header");
    };
    let hstart = 4 + l;
    let hend = hstart.saturating_add(hsize as usize);
    if hend > b.len() {
        return bad("the header is cut off");
    }
    // doctype
    let mut p = hstart;
    let mut doctype = None;
    while p < hend {
        let Some((id, il, _)) = ebml_vint(b, p, true) else {
            return bad("bad header");
        };
        let Some((sz, sl, _)) = ebml_vint(b, p + il, false) else {
            return bad("bad header");
        };
        let ds = p + il + sl;
        let de = ds.saturating_add(sz as usize);
        if de > hend {
            return bad("bad header");
        }
        if id == 0x4282 {
            doctype = Some(String::from_utf8_lossy(&b[ds..de]).into_owned());
        }
        p = de;
    }
    if !matches!(doctype.as_deref(), Some("webm") | Some("matroska")) {
        return bad("the doctype is not webm");
    }
    // segment
    let Some((id, il, _)) = ebml_vint(b, hend, true) else {
        return bad("no segment");
    };
    if id != 0x1853_8067 {
        return bad("no segment");
    }
    let Some((ssize, sl, unknown)) = ebml_vint(b, hend + il, false) else {
        return bad("no segment");
    };
    let sstart = hend + il + sl;
    if !unknown && sstart.saturating_add(ssize as usize) > b.len() {
        return bad("the segment is longer than the file");
    }
    let end = (sstart + 1024 * 1024).min(b.len());
    let has_tracks = b[sstart..end]
        .windows(4)
        .any(|w| w == [0x16, 0x54, 0xAE, 0x6B]);
    if !has_tracks {
        return bad("no tracks");
    }
    Ok(())
}

/// Store checked bytes by hash. Returns the file.
pub fn store(
    dir: &Path,
    cache: &Cache,
    role: &str,
    bytes: &[u8],
    now: i64,
) -> Result<MediaFile, String> {
    let (mime, ext, w, h) = validate(role, bytes)?;
    let sha = crate::digest::sha256_hex(bytes);
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{sha}.{ext}"));
    if !path.exists() {
        // a name of its own per call: two fetches of the same bytes must not share a file
        static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let tmp = dir.join(format!(".{sha}.{}.{n}.tmp", std::process::id()));
        std::fs::write(&tmp, bytes).map_err(|e| e.to_string())?;
        if let Err(e) = std::fs::rename(&tmp, &path) {
            let _ = std::fs::remove_file(&tmp);
            // another store of the same bytes got there first: the file is what we wanted
            if !path.exists() {
                return Err(e.to_string());
            }
        }
    }
    cache.media_put(&sha, mime, bytes.len() as i64, w, h, now);
    Ok(MediaFile {
        sha256: sha,
        path,
        mime: mime.into(),
        bytes: bytes.len(),
        width: w,
        height: h,
    })
}

/// Read a local file an extension named with `{"path": ...}`; it must lie inside one of its
/// `fs_read` roots (symlinks resolved).
pub fn read_local(
    vars: &PathVars,
    fs_read: &[String],
    path: &str,
    role: &str,
) -> Result<Vec<u8>, String> {
    let p = Path::new(path);
    if !p.is_absolute() || !vars.inside(fs_read, p) {
        return Err("the file is not inside a folder this extension may read".into());
    }
    let md = std::fs::metadata(p).map_err(|e| e.to_string())?;
    if md.len() as usize > max_bytes(role) {
        return Err(format!("the file is larger than the {role} limit"));
    }
    std::fs::read(p).map_err(|e| e.to_string())
}

/// The URL or path of a MediaRef object.
pub fn ref_target(m: &Value) -> Option<(&str, bool)> {
    if let Some(u) = m.get("url").and_then(|u| u.as_str()) {
        return Some((u, false));
    }
    m.get("path").and_then(|u| u.as_str()).map(|p| (p, true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniffing() {
        assert_eq!(
            sniff(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0])
                .unwrap()
                .0,
            "image/png"
        );
        assert_eq!(sniff(b"<!doctype html><html>"), None);
        assert_eq!(sniff(b"%PDF-1.7 ...").unwrap().1, "pdf");
        assert_eq!(
            sniff(b"\x00\x00\x00\x18ftypmp42abcd").unwrap().0,
            "video/mp4"
        );
        assert_eq!(
            sniff(b"RIFF\x00\x00\x00\x00WEBPVP8 ").unwrap().0,
            "image/webp"
        );
    }

    #[test]
    fn roles_have_their_limits() {
        assert_eq!(max_bytes("cover"), 10 << 20);
        assert_eq!(max_bytes("trailer"), 200 << 20);
        assert_eq!(max_bytes("manual"), 100 << 20);
        assert!(validate("cover", b"").is_err());
        assert!(validate("cover", b"<html>").is_err());
    }

    fn mp4(extra_mdat: usize, with_moov: bool) -> Vec<u8> {
        let mut v = vec![];
        v.extend_from_slice(&24u32.to_be_bytes());
        v.extend_from_slice(b"ftypisom\0\0\0\0isomiso2");
        if with_moov {
            v.extend_from_slice(&16u32.to_be_bytes());
            v.extend_from_slice(b"moov");
            v.extend_from_slice(&[0u8; 8]);
        }
        v.extend_from_slice(&((8 + extra_mdat) as u32).to_be_bytes());
        v.extend_from_slice(b"mdat");
        v.extend(std::iter::repeat_n(7u8, extra_mdat));
        v
    }

    fn webm(segment_size: Option<usize>, body: &[u8]) -> Vec<u8> {
        let mut v = vec![0x1a, 0x45, 0xdf, 0xa3, 0x87, 0x42, 0x82, 0x84];
        v.extend_from_slice(b"webm");
        v.extend_from_slice(&[0x18, 0x53, 0x80, 0x67]);
        match segment_size {
            Some(n) => {
                // the 8-byte size form: 0x01, then 7 bytes
                v.push(0x01);
                v.extend_from_slice(&(n as u64).to_be_bytes()[1..]);
            }
            None => v.extend_from_slice(&[0x01, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff]),
        }
        v.extend_from_slice(body);
        v
    }

    #[test]
    fn a_playlist_is_refused_for_a_trailer() {
        let m3u8 = b"#EXTM3U\n#EXT-X-VERSION:3\n#EXTINF:4,\nseg0.ts\n";
        assert_eq!(sniff(m3u8), None);
        let e = validate("trailer", m3u8).unwrap_err();
        assert!(e.contains("HLS"), "{e}");
        assert!(validate("cover", m3u8).is_err());
    }

    #[test]
    fn svg_and_html_are_never_media() {
        assert!(
            validate(
                "cover",
                b"<svg xmlns='http://www.w3.org/2000/svg'><script>1</script></svg>"
            )
            .is_err()
        );
        assert!(validate("logo", b"<?xml version='1.0'?><svg></svg>").is_err());
        assert!(validate("trailer", b"<html></html>").is_err());
    }

    #[test]
    fn an_mp4_must_be_whole() {
        let ok = mp4(100, true);
        assert!(
            validate("trailer", &ok).is_ok(),
            "{:?}",
            validate("trailer", &ok)
        );
        // cut off inside the mdat: the box is longer than the file
        let cut = &ok[..ok.len() - 10];
        assert!(validate("trailer", cut).is_err());
        // a header only
        assert!(validate("trailer", &ok[..20]).is_err());
        // a file with no moov
        assert!(validate("trailer", &mp4(50, false)).is_err());
        // ftyp-looking junk
        let mut junk = vec![0u8; 64];
        junk[4..8].copy_from_slice(b"ftyp");
        assert!(validate("trailer", &junk).is_err());
    }

    #[test]
    fn a_webm_must_have_a_header_a_segment_and_tracks() {
        let mut body = vec![0x16, 0x54, 0xAE, 0x6B, 0x80];
        body.extend_from_slice(&[0u8; 20]);
        let ok = webm(None, &body);
        assert!(
            validate("trailer", &ok).is_ok(),
            "{:?}",
            validate("trailer", &ok)
        );
        assert!(
            validate("trailer", &ok[..12]).is_err(),
            "cut inside the header"
        );
        assert!(
            validate("trailer", &webm(None, &[0u8; 30])).is_err(),
            "no tracks"
        );
        // the segment says it is long, the file stops early
        let short = webm(Some(5000), &body);
        assert!(
            validate("trailer", &short).is_err(),
            "{:?}",
            validate("trailer", &short)
        );
        // a good one with a known size that fits
        let fit = webm(Some(body.len()), &body);
        assert!(
            validate("trailer", &fit).is_ok(),
            "{:?}",
            validate("trailer", &fit)
        );
    }
}
