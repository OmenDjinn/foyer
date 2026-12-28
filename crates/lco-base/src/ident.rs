//! The identity witness: what makes a Lutris game "the same game" across reinstalls (spec 4.7).
//! Defined once here (D53, D75); `lco-state` re-exports these and deletes its copies, and
//! `lco-core::restore_plan` (created by the lutris agent, spec 4.8; it does not exist yet) will call them (`lint_one_witness` fails on `rsplit('-')`, `rsplitn(2, '-')` and `rsplit_once('-')` outside this crate, spec 10.9).

/// The Lutris config name's suffix: the part after the last `-` (`rsplit('-').next()`), or the whole name
/// when there is no `-`. Lutris names a game's config `<slug>-<timestamp>`; the slug can change on a reinstall,
/// the timestamp part is the witness. Both sides of a comparison are passed through this function, so a
/// caller may hand it a whole name or an already-cut suffix and get the same answer.
pub fn detail_suffix(configpath: &str) -> &str {
    configpath.rsplit('-').next().unwrap_or(configpath)
}

/// The pieces of a Lutris row the fingerprint is made of.
#[derive(Debug, Clone, Default)]
pub struct LutrisFingerprint<'a> {
    pub configpath: &'a str,
    pub service: &'a str,
    pub service_id: &'a str,
    pub slug: &'a str,
    pub runner: &'a str,
}

/// `svc:<service>:<service_id>`; else `slug:<slug>`. Neither the config name (it changes on reinstall; it
/// travels as the `detail` witness, see [`detail_suffix`]) nor the runner (Lutris 0.5.22 writes `''` on
/// uninstall and a runner again on reinstall) is part of it.
pub fn lutris_fingerprint(f: &LutrisFingerprint) -> String {
    if !f.service_id.is_empty() {
        format!("svc:{}:{}", f.service, f.service_id)
    } else {
        format!("slug:{}", f.slug)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suffix_is_the_part_after_the_last_dash() {
        assert_eq!(detail_suffix("halo-1612345678"), "1612345678");
        assert_eq!(detail_suffix("the-witcher-3-1612345678"), "1612345678");
    }

    #[test]
    fn suffix_of_a_name_without_a_dash_is_the_whole_name() {
        assert_eq!(detail_suffix("1612345678"), "1612345678");
        assert_eq!(detail_suffix(""), "");
    }

    #[test]
    fn suffix_of_a_suffix_is_itself() {
        let s = detail_suffix("a-b-99");
        assert_eq!(detail_suffix(s), s);
    }

    #[test]
    fn a_trailing_dash_gives_an_empty_suffix() {
        assert_eq!(detail_suffix("halo-"), "");
    }

    #[test]
    fn fingerprint_prefers_the_service_id() {
        let f = LutrisFingerprint {
            service: "gog",
            service_id: "123",
            slug: "halo",
            ..Default::default()
        };
        assert_eq!(lutris_fingerprint(&f), "svc:gog:123");
    }

    #[test]
    fn fingerprint_falls_back_to_the_slug_and_ignores_runner_and_config() {
        let f = LutrisFingerprint {
            slug: "halo",
            runner: "wine",
            configpath: "halo-1",
            ..Default::default()
        };
        assert_eq!(lutris_fingerprint(&f), "slug:halo");
        let g = LutrisFingerprint {
            runner: "",
            configpath: "halo-2",
            ..f.clone()
        };
        assert_eq!(lutris_fingerprint(&g), "slug:halo");
    }
}
