use super::*;
use std::sync::Mutex;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/nexus/fixtures")
}

fn canned() -> Client {
    Client::new(Arc::new(CannedWire::new(&fixtures())))
}

/// A wire that keeps what it was asked and answers an empty object.
struct Recording(Mutex<Vec<(String, String, Vec<(String, String)>, Option<String>)>>);

impl Wire for Recording {
    fn call(
        &self,
        method: &str,
        url: &str,
        headers: &[(&str, &str)],
        body: Option<&str>,
    ) -> Result<Value, SourceError> {
        self.0.lock().unwrap().push((
            method.into(),
            url.into(),
            headers
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            body.map(str::to_string),
        ));
        Ok(json!({}))
    }
}

#[test]
fn canned_names() {
    assert_eq!(
        canned_name(
            "GET",
            "https://api.nexusmods.com/v3/games/cyberpunk2077/trending-mods"
        ),
        "get-v3-games-cyberpunk2077-trending-mods.json"
    );
    assert_eq!(
        canned_name("POST", "https://api.nexusmods.com/v3/mods/search"),
        "post-v3-mods-search.json"
    );
    assert_eq!(
        canned_name("GET", "https://api.nexusmods.com/v1/users/validate.json"),
        "get-v1-users-validate-json.json"
    );
    assert_eq!(
        canned_name(
            "GET",
            "https://api.nexusmods.com/v3/games/cyberpunk2077/mod-file-versions/192275/download-link?x=1"
        ),
        "get-v3-games-cyberpunk2077-mod-file-versions-192275-download-link.json"
    );
}

#[test]
fn the_search_body() {
    let q = Query {
        domain: "cyberpunk2077".into(),
        ..Default::default()
    };
    let b = search_body(&q);
    assert_eq!(b["filters"]["games"], json!(["cyberpunk2077"]));
    assert_eq!(b["filters"]["adult"], "exclude");
    assert_eq!(
        b["pagination"],
        json!({"type": "cursor", "page_size": PAGE})
    );
    assert!(b.get("query").is_none());
    assert!(b.get("sort").is_none());
    let q = Query {
        domain: "cyberpunk2077".into(),
        text: "  cyber engine ".into(),
        sort: Some(("new", "desc")),
        adult: true,
        cursor: Some("abc".into()),
    };
    let b = search_body(&q);
    assert_eq!(b["query"], "cyber engine");
    assert_eq!(b["sort"], json!({"field": "new", "direction": "desc"}));
    assert_eq!(b["filters"]["adult"], "include");
    assert_eq!(b["pagination"]["cursor"], "abc");
}

#[test]
fn headers_name_the_application_and_carry_the_key_only_when_set() {
    let rec = Arc::new(Recording(Mutex::new(vec![])));
    let mut c = Client::new(rec.clone());
    let _ = c.trending("cyberpunk2077");
    c.set_key(Some("  abcdefghijklmnopqrstuvwxyz0123456789==  "));
    assert!(c.has_key());
    let _ = c.search(&Query {
        domain: "cyberpunk2077".into(),
        ..Default::default()
    });
    let calls = rec.0.lock().unwrap();
    assert_eq!(calls.len(), 2);
    let (m, url, h, body) = &calls[0];
    assert_eq!(m, "GET");
    assert_eq!(
        url,
        "https://api.nexusmods.com/v3/games/cyberpunk2077/trending-mods"
    );
    assert!(
        h.iter()
            .any(|(k, v)| k == "Application-Name" && v == "Foyer")
    );
    assert!(
        h.iter()
            .any(|(k, v)| k == "Application-Version" && !v.is_empty())
    );
    assert!(!h.iter().any(|(k, _)| k == "apikey"));
    assert!(body.is_none());
    let (m, url, h, body) = &calls[1];
    assert_eq!(m, "POST");
    assert_eq!(url, "https://api.nexusmods.com/v3/mods/search");
    assert!(
        h.iter()
            .any(|(k, v)| k == "apikey" && v == "abcdefghijklmnopqrstuvwxyz0123456789==")
    );
    assert!(body.as_deref().unwrap().contains("\"page_size\""));
    // the key is in no word about the client
    assert_eq!(format!("{c:?}"), "Client { key: set }");
    c.set_key(Some("   "));
    assert!(!c.has_key());
}

#[test]
fn trending_rows_come_with_their_page_numbers() {
    let rows = canned().trending("cyberpunk2077").unwrap();
    assert!(rows.len() >= 3, "{}", rows.len());
    let r = &rows[0];
    assert_eq!(r.name, "Ad System Overhaul");
    assert_eq!(r.author, "Spuddeh");
    assert_eq!(r.game_id, "41617");
    assert_eq!(r.domain, "cyberpunk2077");
    assert!(
        r.thumbnail
            .starts_with("https://staticdelivery.nexusmods.com/"),
        "{}",
        r.thumbnail
    );
    assert!(!r.summary.is_empty());
    assert_eq!(r.id, "");
}

#[test]
fn a_search_page() {
    let page = canned()
        .search(&Query {
            domain: "cyberpunk2077".into(),
            text: "cyber engine".into(),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(page.mods.len(), 3);
    assert_eq!(page.total, Some(7));
    assert!(page.next.as_deref().is_some_and(|c| c.len() > 20));
    let m = &page.mods[0];
    assert_eq!(m.id, "14315125997675");
    assert_eq!(m.game_id, "107");
    assert_eq!(m.domain, "cyberpunk2077");
    assert_eq!(m.name, "Cyber Engine Tweaks");
    assert_eq!(m.author, "yamashi");
    assert_eq!(m.category, "Modders Resources");
    assert_eq!(m.version, "1.39.2");
    assert!(m.endorsements > 100_000 && m.downloads > 1_000_000);
    assert!(m.size_kb > 0);
    assert!(m.created.starts_with("20") && m.updated.starts_with("20"));
    assert!(!m.adult);
}

#[test]
fn a_mod_page() {
    let p = canned().mod_page("cyberpunk2077", "107").unwrap();
    assert_eq!(p.row.id, "14315125997675");
    assert_eq!(p.row.game_id, "107");
    assert_eq!(p.row.name, "Cyber Engine Tweaks");
    assert_eq!(p.row.version, "1.39.2");
    assert_eq!(p.row.author, "yamashi");
    assert_eq!(p.uploader, "yamashi");
    assert_eq!(p.row.category, "Modders Resources");
    assert_eq!(
        p.main_file,
        Some(("14315126189843".into(), "192275".into()))
    );
    assert!(p.tags.iter().any(|t| t == "English"));
    assert!(p.description.contains("[b]Cyber Engine Tweaks[/b]"));
    assert!(p.picture.starts_with("https://"));
    assert_eq!(p.status, "published");
    assert!(p.row.endorsements > 100_000 && p.views > 1_000_000);
    // what the page does not say comes from the list row
    let mut p2 = p.clone();
    p2.fill_from(&ModRow {
        summary: "Scripting framework".into(),
        created: "2020-12-12T22:39:34Z".into(),
        size_kb: 34_109,
        ..Default::default()
    });
    assert_eq!(p2.row.summary, "Scripting framework");
    assert_eq!(p2.row.created, "2020-12-12T22:39:34Z");
    assert_eq!(p2.row.size_kb, 34_109);
}

#[test]
fn files_grouped_by_kind_without_the_removed_ones() {
    let list = canned().files("14315125997675").unwrap();
    assert!(!list.partial);
    let rows = list.rows;
    let kinds: Vec<&str> = rows.iter().map(|r| r.category.as_str()).collect();
    assert_eq!(kinds, ["main", "optional", "old_version"]);
    let main = &rows[0];
    assert_eq!(main.game_id, "192275");
    assert_eq!(main.id, "14315126189843");
    assert_eq!(main.file_name, "Cyber Engine Tweaks");
    assert_eq!(main.name, "CET-1.39.2.zip");
    assert!(main.primary && main.manager_ok && main.cleared);
    assert_eq!(main.scan, "cleared");
    assert_eq!(main.size, 34_927_616);
    assert!(main.downloads > 0);
    assert!(main.description.contains("Main build"));
    assert_eq!(rows[1].file_name, "CET Debug Symbols");
    assert!(!rows[2].primary);
}

#[test]
fn numbers_domains_and_hosts_are_checked_before_an_address_is_made() {
    use super::{domain_ok, id_ok, nexus_host};
    assert!(id_ok("192275") && id_ok("14315126189843"));
    assert!(
        !id_ok("") && !id_ok("12a") && !id_ok("../files") && !id_ok("1234567890123456789012345")
    );
    assert!(
        domain_ok("cyberpunk2077")
            && domain_ok("skyrimspecialedition")
            && domain_ok("the-witcher-3_x")
    );
    assert!(!domain_ok("") && !domain_ok("Cyberpunk") && !domain_ok("a/b") && !domain_ok("a b"));
    assert!(nexus_host(
        "https://cf-files.nexusmods.com/cdn/3333/x.zip?md5=1"
    ));
    assert!(nexus_host("https://nexusmods.com/x"));
    assert!(!nexus_host("http://cf-files.nexusmods.com/x"));
    assert!(!nexus_host("https://nexusmods.com.evil.example/x"));
    assert!(!nexus_host(
        "https://evil.example/?u=https://cf-files.nexusmods.com/x"
    ));
    assert!(!nexus_host("https://cf-files.nexusmods.com@evil.example/x"));
    assert!(!nexus_host("https://evilnexusmods.com/x"));
    assert!(matches!(
        canned().mod_page("cyberpunk2077", "107/../x"),
        Err(SourceError::NotFound)
    ));
    assert!(matches!(canned().files("x"), Err(SourceError::NotFound)));
    assert!(matches!(
        canned().download_links("Cyber", "192275"),
        Err(SourceError::NotFound)
    ));
}

#[test]
fn a_download_link_and_the_account() {
    let l = canned().download_links("cyberpunk2077", "192275").unwrap();
    assert_eq!(l.links.len(), 1);
    assert_eq!(l.links[0].0, "Nexus CDN");
    assert!(l.links[0].1.starts_with("https://cf-files.nexusmods.com/"));
    assert_eq!(l.expires, "2026-12-17T03:00:00Z");
    let mut c = canned();
    assert!(matches!(c.account(), Err(SourceError::Unauthorized(_))));
    c.set_key(Some("abcdefghijklmnopqrstuvwxyz0123456789=="));
    let a = c.account().unwrap();
    assert_eq!(a.name, "someone");
    assert!(a.premium && !a.supporter);
}

#[test]
fn games_and_the_best_match() {
    let g = canned().games_named("cyberpunk").unwrap();
    assert_eq!(g.len(), 2);
    assert_eq!(g[0].domain, "cyberpunk2077");
    assert_eq!(g[0].id, "3333");
    assert_eq!(g[0].mods, 29_191);
    assert_eq!(best_match("Cyberpunk 2077\u{2122}", &g), Some(0));
    assert_eq!(best_match("Cyberpunk 2077: Ultimate Edition", &g), Some(0));
    assert_eq!(best_match("VA-11 Hall-A", &g), Some(1));
    assert_eq!(best_match("Zelda", &g), None);
    assert_eq!(best_match("Anything", &g[..1]), Some(0));
    let w = [
        Game {
            name: "The Witcher 3: Wild Hunt".into(),
            domain: "witcher3".into(),
            mods: 11_298,
            ..Default::default()
        },
        Game {
            name: "The Witcher 2".into(),
            domain: "witcher2".into(),
            mods: 670,
            ..Default::default()
        },
        Game {
            name: "The Witcher".into(),
            domain: "witcher".into(),
            mods: 531,
            ..Default::default()
        },
    ];
    assert_eq!(best_match("The Witcher 3", &w), Some(0));
    assert_eq!(
        best_match("The Witcher 3: Wild Hunt - Game of the Year Edition", &w),
        Some(0)
    );
    assert_eq!(best_match("The Witcher", &w), Some(2));
    assert_eq!(best_match("Witcher", &w), None);
    // find_games drops words until something is found: the canned list answers any name
    let found = canned()
        .find_games("Cyberpunk 2077 Ultimate Edition")
        .unwrap();
    assert_eq!(found.len(), 2);
}

#[test]
fn missing_canned_answers_are_not_found_and_canned_trouble_is_trouble() {
    assert!(matches!(
        canned().mod_page("x", "1"),
        Err(SourceError::NotFound)
    ));
    let dir = std::env::temp_dir().join(format!("lco-nexus-canned-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("get-v1-users-validate-json.json"),
        r#"{"canned": "unauthorized"}"#,
    )
    .unwrap();
    let mut c = Client::new(Arc::new(CannedWire::new(&dir)));
    c.set_key(Some("abcdefghijklmnopqrstuvwxyz0123456789=="));
    assert!(matches!(c.account(), Err(SourceError::Unauthorized(_))));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_endorsement_state_and_the_endorse_call() {
    let c = canned();
    assert_eq!(c.endorsement("cyberpunk2077", "107").unwrap(), "Undecided");
    assert!(matches!(
        c.endorsement("cyberpunk2077", "x"),
        Err(SourceError::NotFound)
    ));
    assert!(c.endorse("cyberpunk2077", "107", "1.39.2").is_ok());
    assert!(matches!(
        c.endorse("Cyber", "107", "1"),
        Err(SourceError::NotFound)
    ));
    // the site's reasons, as a refusal carries them in its text
    match c.endorse("cyberpunk2077", "108", "1") {
        Err(SourceError::Other(w)) => assert!(w.contains("15 minutes"), "{w}"),
        other => panic!("{other:?}"),
    }
    let said = |m: &str| SourceError::Unauthorized(format!("answer 403 {{\"message\":\"{m}\"}}"));
    assert!(
        matches!(super::endorse_trouble(said("NOT_DOWNLOADED_MOD")), SourceError::Other(w) if w.contains("downloaded"))
    );
    assert!(
        matches!(super::endorse_trouble(said("IS_OWN_MOD")), SourceError::Other(w) if w.contains("own mod"))
    );
    assert!(matches!(
        super::endorse_trouble(SourceError::RateLimited(Some(3))),
        SourceError::RateLimited(Some(3))
    ));
}

#[test]
fn a_free_members_link_carries_the_sites_key_and_expiry() {
    // the canned wire names files by the path only, so the same answer serves; the address must still be right
    let c = canned();
    let l = c
        .download_links_with("cyberpunk2077", "192275", Some(("Ab+c/d=", "1766000000")))
        .unwrap();
    assert_eq!(l.links.len(), 1);
    assert!(matches!(
        c.download_links_with("cyberpunk2077", "192275", Some(("abc", "soon"))),
        Err(SourceError::Other(_))
    ));
    let want = format!(
        "{SERVER}/v3/games/cyberpunk2077/mod-file-versions/192275/download-link?key=k1&expires=2"
    );
    assert_eq!(
        canned_name("GET", &want),
        "get-v3-games-cyberpunk2077-mod-file-versions-192275-download-link.json"
    );
}

#[test]
fn an_error_of_a_free_link_never_repeats_the_key() {
    let e = without_key(SourceError::Unavailable(
        "https://api.nexusmods.com/v3/x/download-link?key=Secret123&expires=5: connection failed"
            .into(),
    ));
    let w = match e {
        SourceError::Unavailable(w) => w,
        _ => unreachable!(),
    };
    assert!(!w.contains("Secret123"), "{w}");
    assert!(w.contains("key=\u{2026}&expires=5"), "{w}");
    assert!(w.ends_with("connection failed"), "{w}");
}
