use super::*;
use sha2::Digest;
use std::io::Cursor;
use std::time::Instant;

fn b64(s: &str) -> Vec<u8> {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::new();
    let (mut acc, mut bits) = (0u32, 0);
    for c in s.bytes().filter(|c| *c != b'=') {
        let v = A.iter().position(|a| *a == c).expect("base64") as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    out
}

fn manifest() -> serde_json::Value {
    serde_json::from_str(&Set::built_in().addon[0].1).unwrap()
}

#[test]
fn the_extension_id_comes_from_the_manifest_key() {
    let key = b64(manifest()["key"].as_str().unwrap());
    let sum = sha2::Sha256::digest(&key);
    let id: String = sum[..16]
        .iter()
        .flat_map(|b| [b >> 4, b & 15])
        .map(|n| (b'a' + n) as char)
        .collect();
    assert_eq!(id, EXT_ID);
}

#[test]
fn the_helper_asks_for_no_debugger_and_talks_to_our_host() {
    let m = manifest();
    assert_eq!(m["manifest_version"], 3);
    let perms: Vec<&str> = m["permissions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p.as_str().unwrap())
        .collect();
    assert!(perms.contains(&"nativeMessaging"));
    assert!(!perms.contains(&"debugger"));
    let set = Set::built_in();
    let bg = &set.addon.iter().find(|(n, _)| *n == "bg.js").unwrap().1;
    assert!(bg.contains(&format!("\"{HOST_NAME}\"")));
    assert!(!bg.contains("chrome.debugger"));
}

#[test]
fn the_extension_is_written_once() {
    let t = tempfile::tempdir().unwrap();
    let dir = ext_dir(t.path());
    let set = Set::built_in();
    write_extension(&set, &dir).unwrap();
    for (name, text) in ext_files(&set) {
        assert_eq!(std::fs::read_to_string(dir.join(name)).unwrap(), text);
    }
    let worker = dir.join(ext_worker(&set));
    let before = std::fs::metadata(&worker).unwrap().modified().unwrap();
    std::thread::sleep(Duration::from_millis(20));
    write_extension(&set, &dir).unwrap();
    let after = std::fs::metadata(&worker).unwrap().modified().unwrap();
    assert_eq!(before, after, "an unchanged file is left alone");
    std::fs::write(dir.join("page.js"), "old").unwrap();
    write_extension(&set, &dir).unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.join("page.js")).unwrap(),
        set.addon[2].1
    );
    let names: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(names.len(), 3, "no temporary file left: {names:?}");
}

#[test]
fn worker_scripts_of_other_builds_are_removed() {
    let t = tempfile::tempdir().unwrap();
    let dir = ext_dir(t.path());
    let set = Set::built_in();
    std::fs::create_dir_all(&dir).unwrap();
    for old in ["bg.js", "bg-0badf00d.js", "bg-.js"] {
        std::fs::write(dir.join(old), "old").unwrap();
    }
    // not a worker name: kept
    std::fs::write(dir.join("bg-notes.txt"), "keep").unwrap();
    write_extension(&set, &dir).unwrap();
    let mut names: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    let mut want = vec![
        "bg-notes.txt".to_string(),
        ext_worker(&set),
        "manifest.json".into(),
        "page.js".into(),
    ];
    want.sort();
    assert_eq!(names, want);
}

#[test]
fn the_written_manifest_names_a_worker_and_a_version_made_from_the_files() {
    let set = Set::built_in();
    let v = ext_version(&set);
    let parts: Vec<u32> = v.split('.').map(|p| p.parse().unwrap()).collect();
    assert_eq!(parts.len(), 4, "{v}");
    assert!(
        parts.iter().all(|p| *p <= 0xffff),
        "Chromium takes 0..=65535: {v}"
    );
    assert_eq!(&parts[..2], &[1, 0]);
    assert_eq!(ext_version(&set), v, "the same files give the same version");
    let w = ext_worker(&set);
    assert!(
        w.starts_with("bg-") && w.ends_with(".js") && w.len() == 14,
        "{w}"
    );
    let mut changed = (*set).clone();
    changed.addon[1].1 += "\n// one more line";
    assert_ne!(
        ext_version(&changed),
        v,
        "a changed script gives a new version"
    );
    assert_ne!(ext_worker(&changed), w, "and a new worker name");
    let files = ext_files(&set);
    let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        [w.as_str(), "page.js", "manifest.json"],
        "the manifest last"
    );
    let written: serde_json::Value = serde_json::from_str(&files[2].1).unwrap();
    assert_eq!(written["version"], v.as_str());
    assert_eq!(written["background"]["service_worker"], w.as_str());
    let mut template = manifest();
    template["version"] = v.as_str().into();
    template["background"]["service_worker"] = w.as_str().into();
    assert_eq!(
        written, template,
        "only the version and the worker's name change"
    );
    assert_eq!(files[0].1, set.addon[1].1);
    assert_eq!(files[1].1, set.addon[2].1);
}

#[test]
fn the_host_manifest_names_this_program_and_only_the_helper() {
    let t = tempfile::tempdir().unwrap();
    let exe = Path::new("/usr/bin/lutris-console");
    let p = write_host_manifest(t.path(), exe).unwrap();
    assert_eq!(p.file_name().unwrap(), "org.lutrisconsole.browser.json");
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&p).unwrap()).unwrap();
    assert_eq!(v["name"], HOST_NAME);
    assert_eq!(v["path"], "/usr/bin/lutris-console");
    assert_eq!(v["type"], "stdio");
    assert_eq!(
        v["allowed_origins"],
        serde_json::json!([format!("chrome-extension://{EXT_ID}/")])
    );
}

#[test]
fn the_manifest_of_the_old_browser_goes_and_nothing_else_does() {
    let t = tempfile::tempdir().unwrap();
    let dir = t
        .path()
        .join("BraveSoftware/Brave-Browser/NativeMessagingHosts");
    write_host_manifest(&dir, Path::new("/usr/bin/lutris-console")).unwrap();
    std::fs::write(dir.join("com.other.json"), "{}").unwrap();
    remove_old_manifest_in(t.path());
    assert!(dir.join("com.other.json").exists(), "somebody else's");
    assert!(!dir.join("org.lutrisconsole.browser.json").exists());
    // alone in it: the folder goes, too; what is around it stays
    std::fs::remove_file(dir.join("com.other.json")).unwrap();
    write_host_manifest(&dir, Path::new("/usr/bin/lutris-console")).unwrap();
    remove_old_manifest_in(t.path());
    assert!(!dir.exists());
    assert!(dir.parent().unwrap().exists());
    remove_old_manifest_in(t.path());
}

#[test]
fn the_host_is_known_by_its_first_argument() {
    let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let ours = format!("chrome-extension://{EXT_ID}/");
    assert_eq!(host_origin(&a(&[&ours])), Some(ours.as_str()));
    assert_eq!(host_origin(&a(&["--overlay"])), None);
    assert_eq!(host_origin(&a(&[])), None);
    assert!(origin_ok(&ours));
    assert!(origin_ok(ours.trim_end_matches('/')));
    assert!(!origin_ok(
        "chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/"
    ));
    assert!(!origin_ok(&format!("chrome-extension://{EXT_ID}x/")));
}

#[test]
fn frames_go_both_ways() {
    let mut buf = Vec::new();
    write_frame(&mut buf, br#"{"a":1}"#).unwrap();
    write_frame(&mut buf, b"").unwrap();
    assert_eq!(&buf[..4], &7u32.to_ne_bytes());
    let mut r = Cursor::new(buf);
    assert_eq!(read_frame(&mut r, 100).unwrap().unwrap(), br#"{"a":1}"#);
    assert_eq!(read_frame(&mut r, 100).unwrap().unwrap(), b"");
    assert!(read_frame(&mut r, 100).unwrap().is_none());
}

#[test]
fn bad_frames_are_errors() {
    let mut big = Vec::new();
    big.extend_from_slice(&101u32.to_ne_bytes());
    big.extend(std::iter::repeat_n(b'x', 101));
    assert!(read_frame(&mut Cursor::new(big), 100).is_err());
    assert!(read_frame(&mut Cursor::new(vec![1, 0]), 100).is_err());
    let mut short = 5u32.to_ne_bytes().to_vec();
    short.extend_from_slice(b"ab");
    assert!(read_frame(&mut Cursor::new(short), 100).is_err());
    let huge = vec![b' '; MAX_TO_BROWSER + 1];
    assert!(write_frame(&mut Vec::new(), &huge).is_err());
}

#[test]
fn only_objects_pass_and_on_one_line() {
    assert_eq!(
        one_line(b"{\n \"a\": \"x\\ny\"\n}").unwrap(),
        r#"{"a":"x\ny"}"#
    );
    assert!(one_line(b"[1]").is_none());
    assert!(one_line(b"\"s\"").is_none());
    assert!(one_line(b"{").is_none());
}

#[test]
fn lines_have_a_limit() {
    let mut r = Cursor::new(b"abc\n12345\nxy".to_vec());
    assert_eq!(read_line(&mut r, 4).unwrap().unwrap(), b"abc");
    assert!(read_line(&mut r, 4).is_err());
    let mut r = Cursor::new(b"xy".to_vec());
    assert_eq!(read_line(&mut r, 4).unwrap().unwrap(), b"xy");
    assert!(read_line(&mut r, 4).unwrap().is_none());
}

fn accept_within(l: &std::os::unix::net::UnixListener, d: Duration) -> UnixStream {
    l.set_nonblocking(true).unwrap();
    let end = Instant::now() + d;
    loop {
        match l.accept() {
            Ok((s, _)) => {
                s.set_nonblocking(false).unwrap();
                s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
                return s;
            }
            Err(_) if Instant::now() < end => std::thread::sleep(Duration::from_millis(5)),
            Err(e) => panic!("no connection: {e}"),
        }
    }
}

#[test]
fn the_relay_carries_messages_both_ways_and_waits_for_the_console() {
    let t = tempfile::tempdir().unwrap();
    let sock = t.path().join("browser.sock");
    let (mut brave_in, host_in) = UnixStream::pair().unwrap();
    let (host_out, mut brave_out) = UnixStream::pair().unwrap();
    brave_out
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let s2 = sock.clone();
    let host = std::thread::spawn(move || relay(host_in, host_out, &s2, Duration::from_millis(10)));
    // the console comes after the host
    std::thread::sleep(Duration::from_millis(40));
    let l = std::os::unix::net::UnixListener::bind(&sock).unwrap();
    let console = accept_within(&l, Duration::from_secs(5));
    let mut lines = io::BufReader::new(console.try_clone().unwrap());

    write_frame(&mut brave_in, b"{ \"ev\": \"hello\" }").unwrap();
    write_frame(&mut brave_in, b"[\"not an object\"]").unwrap();
    write_frame(&mut brave_in, br#"{"ev":"state","tabs":[]}"#).unwrap();
    assert_eq!(
        read_line(&mut lines, 1000).unwrap().unwrap(),
        br#"{"ev":"hello"}"#
    );
    assert_eq!(
        read_line(&mut lines, 1000).unwrap().unwrap(),
        br#"{"ev":"state","tabs":[]}"#
    );

    (&console)
        .write_all(b"{\"cmd\":\"state\"}\nnot json\n{\"cmd\":\"back\"}\n")
        .unwrap();
    assert_eq!(
        read_frame(&mut brave_out, 1000).unwrap().unwrap(),
        br#"{"cmd":"state"}"#
    );
    assert_eq!(
        read_frame(&mut brave_out, 1000).unwrap().unwrap(),
        br#"{"cmd":"back"}"#
    );

    // the console restarts: the host connects again
    drop(lines);
    drop(console);
    let console = accept_within(&l, Duration::from_secs(5));
    (&console).write_all(b"{\"cmd\":\"reload\"}\n").unwrap();
    assert_eq!(
        read_frame(&mut brave_out, 1000).unwrap().unwrap(),
        br#"{"cmd":"reload"}"#
    );

    // Brave closes the pipe: the host ends and lets go of the socket
    drop(brave_in);
    host.join().unwrap().unwrap();
    console
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut rest = Vec::new();
    assert_eq!((&console).read_to_end(&mut rest).unwrap(), 0);
}

#[test]
fn the_socket_lives_in_the_guide_runtime_folder() {
    assert_eq!(sock_path().file_name().unwrap(), "browser.sock");
    assert_eq!(
        sock_path().parent(),
        Some(crate::guide::runtime_dir().as_path())
    );
}
