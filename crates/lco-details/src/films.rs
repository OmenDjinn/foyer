//! The addresses of trailers. SPDX-License-Identifier: GPL-3.0-only

const TUBE: &str = "https://www.youtube.com/watch?v=";
/// the Xbox store's trailers, as streams of several sizes
const XBOX: &str = "https://cdn.trailers.xboxservices.com/trailers/";
/// where the catalog still says its older ones are, and where they went
const XBOX_OLD: &str = "https://cdn-dynmedia-1.microsoft.com/";
const XBOX_MOVED: &str =
    "https://cdn.trailers.xboxservices.com/trailers/00000000-0000-0000-0000-000000000000/";

/// The page of a video of YouTube.
pub fn tube_page(id: &str) -> Option<String> {
    let ok = id.len() == 11
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c));
    ok.then(|| format!("{TUBE}{id}"))
}

/// The list the Xbox store names, at the address it is really at.
pub fn xbox_stream(url: &str) -> Option<String> {
    let u = match url.strip_prefix(XBOX_OLD) {
        Some(rest) => format!("{XBOX_MOVED}{rest}"),
        None => url.to_string(),
    };
    let p = u.split('?').next().unwrap_or("");
    let list = !p.contains("..") && p.ends_with(".m3u8");
    (u.starts_with(XBOX) && u.len() < 1000 && list).then_some(u)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_numbers_of_a_video_become_addresses() {
        assert!(tube_page("WShCN-AYHqA").is_some());
        for bad in ["", "WShCN-AYHq", "WShCN-AYHq&", "WShCN-AYHqAA"] {
            assert_eq!(tube_page(bad), None, "{bad}");
        }
    }
    #[test]
    fn the_xbox_store_s_older_lists_went_elsewhere() {
        assert!(xbox_stream(&format!("{XBOX}0/xbox/1/manifest.m3u8")).is_some());
        let old = "is/content/microsoftassets/4d-AVS.m3u8?packagedStreaming=true";
        assert_eq!(
            xbox_stream(&format!("{XBOX_OLD}{old}")),
            Some(format!("{XBOX_MOVED}{old}"))
        );
        for bad in [
            "https://example.com/a.m3u8",
            "https://cdn.trailers.xboxservices.com/trailers/a.mpd",
            "https://cdn.trailers.xboxservices.com/trailers/../a.m3u8",
            "",
        ] {
            assert_eq!(xbox_stream(bad), None, "{bad}");
        }
    }
}
