//! SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::browser::link::Tab;

#[test]
fn web_addresses_stay_as_they_are() {
    assert_eq!(
        address("https://example.com/a?b=1").as_deref(),
        Some("https://example.com/a?b=1")
    );
    assert_eq!(
        address("  HTTP://Example.com  ").as_deref(),
        Some("HTTP://Example.com")
    );
}

#[test]
fn bare_hosts_go_on_https() {
    assert_eq!(
        address("example.com").as_deref(),
        Some("https://example.com")
    );
    assert_eq!(
        address("www.youtube.com/tv#/").as_deref(),
        Some("https://www.youtube.com/tv#/")
    );
    assert_eq!(
        address("en.wikipedia.org/wiki/Halo?x").as_deref(),
        Some("https://en.wikipedia.org/wiki/Halo?x")
    );
    assert_eq!(
        address("example.com:8443/x").as_deref(),
        Some("https://example.com:8443/x")
    );
    assert_eq!(
        address("xn--bcher-kva.example").as_deref(),
        Some("https://xn--bcher-kva.example")
    );
}

#[test]
fn local_hosts_go_on_http() {
    assert_eq!(
        address("localhost:8080").as_deref(),
        Some("http://localhost:8080")
    );
    assert_eq!(
        address("192.168.1.10/admin").as_deref(),
        Some("http://192.168.1.10/admin")
    );
}

#[test]
fn anything_else_is_searched() {
    assert_eq!(
        address("halo infinite").as_deref(),
        Some("https://search.brave.com/search?q=halo+infinite")
    );
    assert_eq!(
        address("c++").as_deref(),
        Some("https://search.brave.com/search?q=c%2B%2B")
    );
    assert_eq!(
        address("hello").as_deref(),
        Some("https://search.brave.com/search?q=hello")
    );
    // a dot is not enough: the last label must be a top-level domain
    assert_eq!(
        address("v1.2").as_deref(),
        Some("https://search.brave.com/search?q=v1.2")
    );
    assert_eq!(
        address("example.com is down").as_deref(),
        Some("https://search.brave.com/search?q=example.com+is+down")
    );
    // the helper opens http and https only
    assert_eq!(
        address("file:///etc/passwd").as_deref(),
        Some("https://search.brave.com/search?q=file%3A%2F%2F%2Fetc%2Fpasswd")
    );
    assert_eq!(
        address("javascript:alert(1)").as_deref(),
        Some("https://search.brave.com/search?q=javascript%3Aalert%281%29")
    );
    assert_eq!(
        address("https://").as_deref(),
        Some("https://search.brave.com/search?q=https%3A%2F%2F")
    );
    assert_eq!(
        address("é").as_deref(),
        Some("https://search.brave.com/search?q=%C3%A9")
    );
}

#[test]
fn an_empty_field_opens_nothing() {
    assert_eq!(address(""), None);
    assert_eq!(address("   "), None);
}

#[test]
fn the_state_file_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("browser.json");
    assert_eq!(read_state(&path), None);
    let st = State {
        connected: true,
        tabs: vec![Tab {
            id: 7,
            title: "A \"page\"".into(),
            url: "https://example.com/".into(),
            loading: true,
            progress: 0.5,
            back: true,
            audible: true,
            ..Tab::default()
        }],
        active: 7,
        text: true,
        ..State::default()
    };
    write_state(&path, &st).unwrap();
    assert_eq!(read_state(&path), Some(st));
    // no private file is left behind
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn a_bad_state_file_reads_as_none() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("browser.json");
    std::fs::write(&path, b"{not json").unwrap();
    assert_eq!(read_state(&path), None);
    // missing fields take their defaults
    std::fs::write(&path, b"{\"connected\":true}").unwrap();
    assert_eq!(
        read_state(&path).map(|s| (s.connected, s.tabs.len())),
        Some((true, 0))
    );
}

#[test]
fn commands_cross_as_datagrams() {
    let cmds = [
        Cmd::Go {
            url: "https://example.com/".into(),
        },
        Cmd::Back,
        Cmd::Forward,
        Cmd::Reload,
        Cmd::Stop,
        Cmd::TabNew { url: None },
        Cmd::TabNew {
            url: Some("https://example.com/".into()),
        },
        Cmd::TabSelect { tab: 3 },
        Cmd::TabClose {
            tab: Some(3),
            home: Some("https://search.brave.com/".into()),
        },
        Cmd::TabClose {
            tab: None,
            home: None,
        },
        Cmd::InsertText {
            text: "héllo\t\"x\"".into(),
        },
    ];
    for c in cmds {
        let d = datagram(&c).unwrap();
        assert!(d.starts_with(b"web\t"));
        assert_eq!(parse_datagram(&d), Some(c));
    }
}

#[test]
fn other_datagrams_are_not_commands() {
    assert_eq!(parse_datagram(b"open"), None);
    assert_eq!(parse_datagram(b"set\t1\tpad"), None);
    assert_eq!(parse_datagram(b"web"), None);
    assert_eq!(parse_datagram(b"web\t{\"cmd\":\"nope\"}"), None);
    assert_eq!(parse_datagram(b"webx\t{\"cmd\":\"back\"}"), None);
    // a slot name is never taken for a command, nor a command for a slot name
    assert_eq!(
        crate::guide_sound::parse_slot(&datagram(&Cmd::Back).unwrap()),
        None
    );
}

#[test]
fn the_longest_typed_text_fits() {
    let text: String = std::iter::repeat_n('\u{1F600}', MAX_TYPED).collect();
    assert!(datagram(&Cmd::InsertText { text }).is_some());
    let text: String = std::iter::repeat_n('"', MAX_TYPED).collect();
    assert!(datagram(&Cmd::InsertText { text }).is_some());
    let text: String = std::iter::repeat_n('a', MAX_DATAGRAM).collect();
    assert_eq!(datagram(&Cmd::InsertText { text }), None);
}
