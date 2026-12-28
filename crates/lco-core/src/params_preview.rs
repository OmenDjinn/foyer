//! The live preview of a choice (`Params.preview`, End 3 E3-2b.2): which parameter has one, and what the two members
//! `Params.preview-key` and `Params.preview-id` then say. Host-neutral: the NXE host and the Hub both call it.
//! SPDX-License-Identifier: GPL-3.0-only

/// What `Params.preview(key, id)` makes of its two words: only the backdrop has a preview. The answer is the new
/// `(preview-key, preview-id)`; an empty `id` puts the saved choice back (an empty key). `None`: nothing to preview, nothing
/// changes.
pub fn rule(key: &str, id: &str) -> Option<(String, String)> {
    (key == "backdrop").then(|| {
        let shown = if id.is_empty() { "" } else { "backdrop" };
        (shown.to_string(), id.to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_backdrop_has_a_preview() {
        assert_eq!(
            rule("backdrop", "sky-3"),
            Some(("backdrop".into(), "sky-3".into()))
        );
        assert_eq!(rule("variant", "dark"), None);
    }

    #[test]
    fn an_empty_id_puts_the_saved_choice_back() {
        assert_eq!(rule("backdrop", ""), Some((String::new(), String::new())));
    }
}
