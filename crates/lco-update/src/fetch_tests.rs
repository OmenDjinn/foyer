use super::*;
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

/// What the server does with one request.
enum Do {
    /// send this head and body
    Send(&'static str, Vec<u8>),
    /// say that `usize` bytes come, send these, and hang up
    Cut(&'static str, usize, Vec<u8>),
    /// the same, but say nothing more instead of hanging up
    Hang(&'static str, usize, Vec<u8>),
}

/// A server on this PC that answers the n-th request with the n-th answer. Gives its address and the requests it got.
fn server(answers: Vec<Do>) -> (Url, Arc<Mutex<Vec<String>>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = Url::parse(&format!("http://{}/latest.json", l.local_addr().unwrap())).unwrap();
    let got = Arc::new(Mutex::new(vec![]));
    let log = got.clone();
    std::thread::spawn(move || {
        for a in answers {
            let Ok((s, _)) = l.accept() else { return };
            log.lock().unwrap().push(request(&s));
            // one that hangs must not keep the next request waiting
            std::thread::spawn(move || answer(s, a));
        }
    });
    (at, got)
}

fn request(s: &TcpStream) -> String {
    let mut all = String::new();
    for l in BufReader::new(s).lines().map_while(Result::ok) {
        if l.is_empty() {
            break;
        }
        all += &(l.to_lowercase() + "\n");
    }
    all
}

fn answer(mut s: TcpStream, a: Do) {
    let (head, says, body, hang) = match a {
        Do::Send(h, b) => (h, b.len(), b, false),
        Do::Cut(h, n, b) => (h, n, b, false),
        Do::Hang(h, n, b) => (h, n, b, true),
    };
    let _ = write!(
        s,
        "HTTP/1.1 {head}\r\nContent-Length: {says}\r\nConnection: close\r\n\r\n"
    );
    let _ = s.write_all(&body);
    let _ = s.flush();
    if hang {
        std::thread::sleep(Duration::from_millis(900));
    }
}

fn body() -> Vec<u8> {
    (0..300_000u32).map(|n| (n * 7 % 251) as u8).collect()
}

fn package(b: &[u8]) -> Package {
    Package {
        url: "a.zip".into(),
        size: b.len() as u64,
        unpacked: 1,
        sha256: crate::sums::of(b),
    }
}

fn index_text(version: &str) -> Vec<u8> {
    let i = Index {
        format: 1,
        version: crate::Version::parse(version).unwrap(),
        time: 5,
        notes: "n".into(),
        db: 0,
        files: BTreeMap::new(),
    };
    serde_json::to_vec(&i).unwrap()
}

/// Fetch `b` from a server with these answers. Gives the result, what is in the part, and the requests.
fn fetch(b: &[u8], part: &[u8], answers: Vec<Do>) -> (Result<(), Trouble>, Vec<u8>, Vec<String>) {
    let t = tempfile::tempdir().unwrap();
    let f = t.path().join("x.part");
    if !part.is_empty() {
        std::fs::write(&f, part).unwrap();
    }
    let (at, got) = server(answers);
    let mut last = 0;
    let r = Net::quick().package(
        &Source::Web(at),
        &package(b),
        &f,
        &AtomicBool::new(false),
        &mut |n| last = n,
    );
    if r.is_ok() && !part.is_empty() && part.len() < b.len() {
        assert_eq!(last, b.len() as u64, "it tells how much is there");
    }
    let have = std::fs::read(&f).unwrap_or_default();
    let got = got.lock().unwrap().clone();
    (r, have, got)
}

const RANGE: &str = "206 Partial Content\r\nContent-Range: bytes 100000-299999/300000";

#[test]
fn a_package_comes_whole() {
    let b = body();
    let (r, have, got) = fetch(&b, &[], vec![Do::Send("200 OK", b.clone())]);
    assert_eq!(r, Ok(()));
    assert!(have == b);
    assert!(got[0].starts_with("get /a.zip http/1.1"), "{}", got[0]);
    assert!(!got[0].contains("range:"));
}

#[test]
fn a_request_says_nothing_about_this_pc() {
    let b = body();
    let (_, _, got) = fetch(&b, &[], vec![Do::Send("200 OK", b.clone())]);
    let names: Vec<&str> = got[0]
        .lines()
        .skip(1)
        .filter_map(|l| l.split(':').next())
        .collect();
    for n in &names {
        assert!(
            ["host", "user-agent", "accept", "accept-encoding"].contains(n),
            "{}",
            got[0]
        );
    }
    let agent = got[0]
        .lines()
        .find(|l| l.starts_with("user-agent"))
        .unwrap();
    assert!(agent.starts_with("user-agent: ureq/"), "{agent}");
}

#[test]
fn a_cut_download_goes_on_where_it_stopped() {
    let b = body();
    let (r, have, got) = fetch(
        &b,
        &[],
        vec![
            Do::Cut("200 OK", b.len(), b[..100_000].to_vec()),
            Do::Send(RANGE, b[100_000..].to_vec()),
        ],
    );
    assert_eq!(r, Ok(()));
    assert!(have == b);
    assert!(got[1].contains("range: bytes=100000-"), "{}", got[1]);
}

#[test]
fn silence_ends_a_try_and_the_next_one_goes_on() {
    let b = body();
    let (r, have, _) = fetch(
        &b,
        &[],
        vec![
            Do::Hang("200 OK", b.len(), b[..100_000].to_vec()),
            Do::Send(RANGE, b[100_000..].to_vec()),
        ],
    );
    assert_eq!(r, Ok(()));
    assert!(have == b);
}

#[test]
fn an_answer_that_does_not_fit_starts_over() {
    let b = body();
    let part = &b[..100_000];
    for (first, requests) in [
        // the server does not know ranges, another place, another file, "not satisfiable"
        (Do::Send("200 OK", b.clone()), 1),
        (
            Do::Send(
                "206 Partial Content\r\nContent-Range: bytes 0-299999/300000",
                b.clone(),
            ),
            2,
        ),
        (
            Do::Send(
                "206 Partial Content\r\nContent-Range: bytes 100000-399999/400000",
                b.clone(),
            ),
            2,
        ),
        (Do::Send("206 Partial Content", b.clone()), 2),
        (Do::Send("416 Range Not Satisfiable", vec![]), 2),
    ] {
        let (r, have, got) = fetch(&b, part, vec![first, Do::Send("200 OK", b.clone())]);
        assert_eq!(r, Ok(()));
        assert!(have == b);
        assert_eq!(got.len(), requests);
    }
}

#[test]
fn an_error_of_the_server_changes_nothing() {
    let b = body();
    let part = &b[..1000];
    for (head, want) in [
        ("404 Not Found", Trouble::Gone),
        ("410 Gone", Trouble::Gone),
        ("503 Service Unavailable", Trouble::Status(503)),
        (
            "302 Found\r\nLocation: http://example.org/",
            Trouble::Status(302),
        ),
    ] {
        let (r, have, _) = fetch(&b, part, vec![Do::Send(head, b"<html>".to_vec())]);
        assert_eq!(r, Err(want));
        assert!(have == part, "{head}: the part is as it was");
    }
}

#[test]
fn a_damaged_download_is_thrown_away() {
    let b = body();
    let mut bad = b.clone();
    bad[5] ^= 1;
    let (r, have, _) = fetch(&b, &[], vec![Do::Send("200 OK", bad.clone())]);
    assert!(matches!(r, Err(Trouble::Broken(_))), "{r:?}");
    assert!(have.is_empty());
    // one that lies there whole is checked without a request
    let (r, have, got) = fetch(&b, &b, vec![]);
    assert_eq!((r, got.len()), (Ok(()), 0));
    assert!(have == b);
    let (r, ..) = fetch(&b, &bad, vec![]);
    assert!(matches!(r, Err(Trouble::Broken(_))));
    // one that is longer cannot be the start of it
    let long = [b.clone(), vec![1, 2, 3]].concat();
    let (r, have, _) = fetch(&b, &long, vec![Do::Send("200 OK", b.clone())]);
    assert_eq!(r, Ok(()));
    assert!(have == b);
}

#[test]
fn a_server_that_sends_more_than_it_should_is_not_followed() {
    let b = body();
    let more = [b.clone(), vec![0; 50_000]].concat();
    let (r, have, _) = fetch(&b, &[], vec![Do::Send("200 OK", more)]);
    assert_eq!(r, Ok(()));
    assert_eq!(have.len(), b.len());
}

#[test]
fn it_gives_up_when_nothing_comes_again_and_again() {
    let b = body();
    let cut = || Do::Cut("200 OK", b.len(), vec![]);
    let (r, _, got) = fetch(&b, &[], vec![cut(), cut(), cut(), cut()]);
    assert_eq!(r, Err(Trouble::Cut));
    assert_eq!(got.len(), 4, "once and three more times");
    // nobody there at all
    let dead = Url::parse("http://127.0.0.1:1/latest.json").unwrap();
    assert_eq!(
        Net::quick().index(&Source::Web(dead)).unwrap_err(),
        Trouble::Offline
    );
}

#[test]
fn it_stops_when_it_is_told_to() {
    let t = tempfile::tempdir().unwrap();
    let b = body();
    let (at, _) = server(vec![Do::Send("200 OK", b.clone())]);
    let stop = AtomicBool::new(false);
    let r = Net::quick().package(
        &Source::Web(at),
        &package(&b),
        &t.path().join("x.part"),
        &stop,
        &mut |n| {
            if n > 0 {
                stop.store(true, Ordering::Relaxed)
            }
        },
    );
    assert_eq!(r, Err(Trouble::Stopped));
}

#[test]
fn the_index_is_read_or_it_says_why_not() {
    let look = |a: Do| Net::quick().index(&Source::Web(server(vec![a]).0));
    let i = look(Do::Send("200 OK", index_text("0.2.0"))).unwrap();
    assert_eq!(i.version.to_string(), "0.2.0");
    for (a, want) in [
        (Do::Send("404 Not Found", vec![]), Trouble::Nothing),
        (Do::Send("500 No", vec![]), Trouble::Status(500)),
        (
            Do::Send("200 OK", br#"{"format":7}"#.to_vec()),
            Trouble::Newer(7),
        ),
        (Do::Hang("200 OK", 500, b"{".to_vec()), Trouble::Cut),
    ] {
        assert_eq!(look(a).unwrap_err(), want);
    }
    for bad in [b"<html>".to_vec(), vec![b' '; 70_000]] {
        let r = look(Do::Send("200 OK", bad));
        assert!(matches!(r, Err(Trouble::Broken(_))), "{r:?}");
    }
}

/// A server that does not speak TLS where it should: that is no missing connection.
#[test]
fn an_answer_that_proves_nothing_is_not_safe() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = Url::parse(&format!("https://{}/latest.json", l.local_addr().unwrap())).unwrap();
    std::thread::spawn(move || {
        let (mut s, _) = l.accept().unwrap();
        let _ = s.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\n\r\n");
        // what the other side still says is read, so that the answer is not lost with the connection
        let _ = std::io::copy(&mut s, &mut std::io::sink());
    });
    let r = Net::quick().index(&Source::Web(at));
    assert_eq!(r.unwrap_err(), Trouble::Unsafe);
    // nobody there
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let at = Url::parse(&format!("https://{}/latest.json", l.local_addr().unwrap())).unwrap();
    drop(l);
    let r = Net::quick().index(&Source::Web(at));
    assert_eq!(r.unwrap_err(), Trouble::Offline);
}

/// GitHub sends every file of a release from another server. By hand: `cargo test -p lco-update github -- --ignored`
#[test]
#[ignore = "needs the network"]
fn a_file_of_a_release_on_github_comes_and_goes_on() {
    // a small file of another project, at the same kind of address as ours
    let at = "https://github.com/phantomptr/ps5upload/releases/latest/download/latest.json";
    let Source::Web(u) = Source::parse(at).unwrap() else {
        panic!("{at}")
    };
    let net = Net::default();
    // it is reached, and it is no index of ours
    let r = net.index(&Source::Web(u.clone()));
    assert!(
        matches!(r, Err(Trouble::Broken(_) | Trouble::Newer(_))),
        "{r:?}"
    );
    let mut whole = vec![];
    let r = net.get(&u, None, 0).unwrap();
    assert_eq!(r.status().as_u16(), 200);
    r.into_body()
        .into_reader()
        .take(INDEX_MOST)
        .read_to_end(&mut whole)
        .unwrap();
    // half of it is there
    let dir = tempfile::tempdir().unwrap();
    let part = dir.path().join("x.part");
    let half = whole.len() / 2;
    std::fs::write(&part, &whole[..half]).unwrap();
    let mut told = vec![];
    let p = Package {
        url: u.to_string(),
        ..package(&whole)
    };
    let stop = AtomicBool::new(false);
    net.package(&Source::Web(u), &p, &part, &stop, &mut |n| told.push(n))
        .unwrap();
    assert_eq!(told.first(), Some(&(half as u64)), "it began anew");
    assert_eq!(std::fs::read(&part).unwrap(), whole);
}

#[test]
fn a_folder_serves_as_well() {
    let t = tempfile::tempdir().unwrap();
    let from = Source::Folder(t.path().into());
    assert_eq!(Net::quick().index(&from), Err(Trouble::Nothing));
    std::fs::write(t.path().join(INDEX), index_text("0.2.0")).unwrap();
    assert!(Net::quick().index(&from).is_ok());
    let b = body();
    let part = t.path().join("x.part");
    let get = |url: &str| {
        let p = Package {
            url: url.into(),
            ..package(&b)
        };
        Net::quick().package(&from, &p, &part, &AtomicBool::new(false), &mut |_| ())
    };
    assert_eq!(get("a.zip"), Err(Trouble::Gone));
    std::fs::write(t.path().join("a.zip"), &b).unwrap();
    std::fs::write(&part, &b[..5000]).unwrap();
    // the address of a published release: here its file name counts
    assert_eq!(
        get("https://github.com/x/y/releases/download/v1/a.zip"),
        Ok(())
    );
    assert!(std::fs::read(&part).unwrap() == b);
    std::fs::remove_file(&part).unwrap();
    // a folder in its place, a name that leads out of it
    std::fs::create_dir(t.path().join("d")).unwrap();
    assert!(matches!(get("d"), Err(Trouble::Disk(_))));
    assert!(matches!(get("x/.."), Err(Trouble::Broken(_))));
    assert!(matches!(get(""), Err(Trouble::Broken(_))));
}

#[test]
fn only_safe_addresses_are_taken() {
    assert_eq!(
        Source::parse(""),
        Ok(Source::Web(Url::parse(RELEASES).unwrap()))
    );
    assert_eq!(Source::parse("/a/b"), Ok(Source::Folder("/a/b".into())));
    for ok in [
        "https://example.org/latest.json",
        "http://127.0.0.1:81/latest.json",
        "http://localhost/latest.json",
        "http://[::1]:5/latest.json",
    ] {
        assert!(Source::parse(ok).is_ok(), "{ok}");
    }
    for no in [
        "http://example.org/latest.json",
        "http://127.0.0.1.example.org/latest.json",
        "http://localhost.example.org/",
        "https://me:secret@example.org/latest.json",
        "ftp://example.org/latest.json",
        "file:///etc/passwd",
        "latest.json",
    ] {
        assert!(Source::parse(no).is_err(), "{no}");
    }
    let base = Source::parse("https://example.org/r/latest/latest.json").unwrap();
    for (url, want) in [
        ("a.zip", Some("https://example.org/r/latest/a.zip")),
        (
            "https://example.org/r/v1/a.zip",
            Some("https://example.org/r/v1/a.zip"),
        ),
        ("https://example.com/r/v1/a.zip", None),
        ("http://example.org/r/v1/a.zip", None),
        ("https://example.org:444/a.zip", None),
        ("//example.com/a.zip", None),
        ("https://me@example.org/a.zip", None),
        ("/etc/passwd", Some("https://example.org/etc/passwd")),
    ] {
        let want = want.map(|w| Source::Web(Url::parse(w).unwrap()));
        assert_eq!(base.package(url).ok(), want, "{url}");
    }
}
