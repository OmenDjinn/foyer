use super::*;

#[test]
fn counts_read_short() {
    assert_eq!(count_text(0), "0");
    assert_eq!(count_text(999), "999");
    assert_eq!(count_text(1_000), "1k");
    assert_eq!(count_text(1_234), "1.2k");
    assert_eq!(count_text(9_950), "10k");
    assert_eq!(count_text(254_150), "254k");
    assert_eq!(count_text(999_600), "1M");
    assert_eq!(count_text(1_000_000), "1M");
    assert_eq!(count_text(5_565_671), "5.6M");
    assert_eq!(count_text(21_275_306), "21M");
    assert_eq!(count_text(2_052_230_534), "2.1G");
    assert_eq!(
        stats_text(254_150, 21_275_306),
        "254k endorsements \u{b7} 21M downloads"
    );
    assert_eq!(stats_text(0, 217_419), "217k downloads");
    assert_eq!(stats_text(0, 0), "");
}

#[test]
fn sizes_and_times() {
    assert_eq!(kb_text(34_109), "33 MB");
    assert_eq!(kb_text(4), "4 KB");
    assert_eq!(kb_text(0), "");
    assert_eq!(parse_time("2026-12-17T01:52:28Z"), Some(1_797_472_348));
    assert_eq!(parse_time("2020-12-12T22:39:34Z"), Some(1_607_812_774));
    assert_eq!(parse_time("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(
        parse_time("2024-04-16T22:28:11.123+02:00"),
        Some(1_713_299_291)
    );
    assert_eq!(parse_time("nope"), None);
    assert_eq!(parse_time("2026-13-01T00:00:00Z"), None);
    let now = 1_797_600_000;
    assert_eq!(ago_text(now - 10, now), "just now");
    assert_eq!(ago_text(now - 5 * 60, now), "5 minutes ago");
    assert_eq!(ago_text(now - 3600, now), "1 hour ago");
    assert_eq!(ago_text(now - 2 * 3600, now), "2 hours ago");
    assert_eq!(ago_text(now - 30 * 3600, now), "yesterday");
    assert_eq!(ago_text(now - 5 * 86_400, now), "5 days ago");
    assert_eq!(ago_text(now - 21 * 86_400, now), "3 weeks ago");
    assert_eq!(ago_text(now - 70 * 86_400, now), "2 months ago");
    assert_eq!(ago_text(now - 400 * 86_400, now), "a year ago");
    assert_eq!(ago_text(now - 3 * 366 * 86_400, now), "3 years ago");
    assert_eq!(ago_text(now + 100, now), "just now");
    assert_eq!(
        when_text("updated", "2026-12-17T01:52:28Z", now),
        "updated yesterday"
    );
    assert_eq!(when_text("updated", "", now), "");
}

#[test]
fn the_tabs() {
    assert_eq!(TABS.len(), 5);
    for i in 0..5 {
        assert_eq!(Tab::at(i).index(), i);
    }
    assert_eq!(Tab::at(9), Tab::Trending);
    assert_eq!(Tab::Trending.sort(), None);
    assert_eq!(Tab::Latest.sort(), Some(("new", "desc")));
    assert_eq!(Tab::Search.sort_text(), "Most downloaded first");
    let m = ModWords {
        endorsements: 1_128,
        downloads: 217_419,
        created: "new 2 years ago".into(),
        updated: "updated 7 weeks ago".into(),
    };
    assert_eq!(Tab::Trending.side(&m), "217k downloads");
    assert_eq!(Tab::Latest.side(&m), "new 2 years ago");
    assert_eq!(Tab::Updated.side(&m), "updated 7 weeks ago");
    assert_eq!(Tab::Endorsed.side(&m), "1.1k endorsements");
}

#[test]
fn the_sites_markup_becomes_words() {
    let t = "[size=3][url=https://wiki.example/x][u][size=3]Please read the Wiki![/size][/u][/url][/size]\n<br />\n<br />[b]Cyber Engine Tweaks[/b] is a framework &amp; more.<br />[list][*]one[*]two[/list][img]https://x/y.png[/img]End &#39;quoted&#39; &lt;tag&gt;";
    let p = plain_text(t);
    assert_eq!(
        p,
        "Please read the Wiki!\n\nCyber Engine Tweaks is a framework & more.\n\n\u{2022} one\n\u{2022} two\nEnd 'quoted' <tag>"
    );
    assert_eq!(plain_text(""), "");
    assert_eq!(plain_text("plain words"), "plain words");
    assert_eq!(plain_text("a [b]bold[/b] b"), "a bold b");
    assert_eq!(plain_text("<p>one</p><p>two</p>"), "one\ntwo");
    assert_eq!(plain_text("odd [unclosed"), "odd [unclosed");
    assert_eq!(plain_text("fish & chips"), "fish & chips");
    // prose in brackets or with a lone angle stays; only the site's own tags go
    assert_eq!(
        plain_text("copy to [bin/x64] and run"),
        "copy to [bin/x64] and run"
    );
    assert_eq!(plain_text("array[0] = 1"), "array[0] = 1");
    assert_eq!(plain_text("[Optional] a file"), "[Optional] a file");
    assert_eq!(plain_text("if a < b then"), "if a < b then");
    assert_eq!(plain_text("1 <2> 3"), "1 <2> 3");
    assert_eq!(
        plain_text("[IMG]https://x/Y.PNG[/IMG]After CAPS"),
        "After CAPS"
    );
    assert_eq!(plain_text("[img]https://x/y.png"), "");
    assert_eq!(
        plain_text("<table><tr><td>a</td><td>b</td></tr></table>"),
        "a b"
    );
}

#[test]
fn short_cuts_at_a_word() {
    assert_eq!(short("one two three", 100), "one two three");
    assert_eq!(short("one  two\nthree", 100), "one two three");
    assert_eq!(
        short("Scripting framework for modders and quality of life", 30),
        "Scripting framework for\u{2026}"
    );
    assert_eq!(short("abcdefghijklmnop", 5), "abcde\u{2026}");
}

#[test]
fn categories_and_addresses() {
    assert_eq!(category_words("main"), ("Main files", 0));
    assert_eq!(category_words("old_version"), ("Old versions", 4));
    assert_eq!(category_words("whatever"), ("Other files", 6));
    assert_eq!(category_word("update"), "Update");
    assert_eq!(category_word("x"), "");
    assert_eq!(
        mod_url("cyberpunk2077", "107"),
        "https://www.nexusmods.com/cyberpunk2077/mods/107"
    );
    assert_eq!(
        file_url("cyberpunk2077", "107", "192275"),
        "https://www.nexusmods.com/cyberpunk2077/mods/107?tab=files&file_id=192275&nmm=1"
    );
    assert_eq!(
        ids_of_url("https://www.nexusmods.com/cyberpunk2077/mods/41617"),
        Some(("cyberpunk2077".into(), "41617".into()))
    );
    assert_eq!(
        ids_of_url("https://www.nexusmods.com/cyberpunk2077/mods/41617?tab=files"),
        Some(("cyberpunk2077".into(), "41617".into()))
    );
    assert_eq!(ids_of_url("https://www.nexusmods.com/cyberpunk2077"), None);
    assert_eq!(
        ids_of_url("https://www.nexusmods.com/cyberpunk2077/images/3"),
        None
    );
}

#[test]
fn names_keys_and_the_account_line() {
    assert_eq!(plain_name("Cyberpunk 2077\u{2122}"), "cyberpunk2077");
    assert_eq!(
        plain_name("The Witcher 3: Wild Hunt"),
        "thewitcher3wildhunt"
    );
    assert_eq!(key_looks_right(""), Ok(()));
    assert_eq!(
        key_looks_right("short"),
        Err("It is too short to be a Nexus API key.")
    );
    assert!(key_looks_right("abcdefghijklmnopqrstuvwxyz0123456789+/=--").is_ok());
    assert!(key_looks_right("abcdefghijklmnopqrstuvwxyz 0123456789").is_err());
    assert_eq!(account_line(None, false, ""), "No API key: browsing only");
    assert_eq!(
        account_line(Some("Alex"), true, ""),
        "Signed in as Alex \u{b7} Premium"
    );
    assert_eq!(account_line(Some("Alex"), false, ""), "Signed in as Alex");
    assert_eq!(
        account_line(Some("Alex"), true, "The key was refused"),
        "The key was refused"
    );
}

#[test]
fn an_nxm_link_is_read_and_checked() {
    let l = parse_nxm(
        "nxm://cyberpunk2077/mods/107/files/192275?key=AbC-d_ef12&expires=1766000000&user_id=99",
    )
    .unwrap();
    assert_eq!(l.domain, "cyberpunk2077");
    assert_eq!((l.mod_id.as_str(), l.file_id.as_str()), ("107", "192275"));
    assert_eq!(l.key, "AbC-d_ef12");
    assert_eq!(l.expires, 1_766_000_000);
    assert_eq!(l.user_id, "99");
    // the scheme in capitals, a domain in capitals, no user id
    let l = parse_nxm("NXM://SkyrimSpecialEdition/mods/1/files/2?key=12345678&expires=5").unwrap();
    assert_eq!(l.domain, "skyrimspecialedition");
    assert_eq!(l.user_id, "");
    for bad in [
        "https://www.nexusmods.com/cyberpunk2077/mods/107",
        "nxm://cyberpunk2077/mods/107?key=12345678&expires=5",
        "nxm://cyber punk/mods/107/files/1?key=12345678&expires=5",
        "nxm://cyberpunk2077/mods/1x7/files/1?key=12345678&expires=5",
        "nxm://cyberpunk2077/mods/107/files/1?expires=5",
        "nxm://cyberpunk2077/mods/107/files/1?key=short&expires=5",
        "nxm://cyberpunk2077/mods/107/files/1?key=12345678",
        "nxm://cyberpunk2077/mods/107/files/1?key=12345678&expires=soon",
        "nxm://cyberpunk2077/mods/107/files/1?key=12345678&expires=5&user_id=me",
        "nxm://cyberpunk2077/mods/107/files/1?key=a%20b/../c&expires=5",
    ] {
        assert!(parse_nxm(bad).is_err(), "{bad}");
    }
}

#[test]
fn the_endorse_row_words_follow_the_site_and_the_download() {
    assert_eq!(endorse_words("Endorsed", None, 1000), "Endorsed");
    assert_eq!(endorse_words("Endorsed", Some(990), 1000), "Endorsed");
    assert_eq!(endorse_words("Undecided", None, 1000), "Endorse");
    assert_eq!(endorse_words("Abstained", None, 1000), "Endorse");
    assert_eq!(endorse_words("", None, 1000), "");
    assert_eq!(endorse_words("", Some(0), 1000), "Endorse");
    assert_eq!(
        endorse_words("Undecided", Some(1000), 1000),
        "Endorse in 15 min"
    );
    assert_eq!(
        endorse_words("Undecided", Some(1000), 1000 + 14 * 60 + 1),
        "Endorse in 1 min"
    );
    assert_eq!(
        endorse_words("Undecided", Some(1000), 1000 + 15 * 60),
        "Endorse"
    );
}

#[test]
fn a_clock_that_went_back_does_not_lengthen_the_wait_and_the_link_prints_no_key() {
    assert_eq!(
        endorse_words("Undecided", Some(5_000), 1_000),
        "Endorse in 15 min"
    );
    let l =
        parse_nxm("nxm://cyberpunk2077/mods/107/files/1?key=SecretKey_12345&expires=5&user_id=1")
            .unwrap();
    let shown = format!("{l:?}");
    assert!(!shown.contains("SecretKey"), "{shown}");
    assert!(shown.contains("redacted"), "{shown}");
}
