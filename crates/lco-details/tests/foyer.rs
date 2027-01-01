//! Both ends: Foyer looks a game up through a version that is a program of its own, installed as a part, with a page that answers on
//! this computer; and through what is built in when that version is broken.
use lco_details::{PROGRAM, SHEET};
use lco_media::facts::{Facts, Said, disk, game};
use serde_json::json;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

/// A page that knows how a game runs, and nothing else.
fn page() -> (std::net::SocketAddr, Arc<Mutex<Vec<String>>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let (at, asked) = (l.local_addr().unwrap(), Arc::new(Mutex::new(vec![])));
    let a = asked.clone();
    std::thread::spawn(move || {
        for mut c in l.incoming().flatten() {
            let mut b = [0; 4096];
            let n = c.read(&mut b).unwrap_or(0);
            let first = String::from_utf8_lossy(&b[..n]);
            let path = first.split_whitespace().nth(1).unwrap_or("").to_string();
            let body = json!({"tier": "gold", "total": 1200}).to_string();
            let (code, body) = match path.contains("/reports/summaries/7.json") {
                true => ("200 OK", body.as_str()),
                false => ("404 Not Found", ""),
            };
            a.lock().unwrap().push(path);
            let _ = write!(
                c,
                "HTTP/1.1 {code}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    (at, asked)
}

/// Puts a version there, as an update does.
fn install(root: &Path, version: &str, program: &[u8]) {
    let part = root.join("lutris-console/components/details");
    let tree = part.join("versions").join(version).join("tree");
    std::fs::create_dir_all(tree.join("bin")).unwrap();
    let sheet = include_str!("../details.json");
    let mine = serde_json::from_str::<serde_json::Value>(sheet).unwrap()["version"].clone();
    let sheet = sheet.replacen(mine.as_str().unwrap(), version, 1);
    std::fs::write(tree.join(SHEET), sheet).unwrap();
    std::fs::write(tree.join(PROGRAM), program).unwrap();
    std::fs::set_permissions(tree.join(PROGRAM), std::fs::Permissions::from_mode(0o755)).unwrap();
    let new = part.join("new");
    std::os::unix::fs::symlink(format!("versions/{version}"), &new).unwrap();
    std::fs::rename(new, part.join("current")).unwrap();
}

/// The programs of this name that this one started.
fn children(name: &str) -> Vec<PathBuf> {
    let me = format!("PPid:\t{}\n", std::process::id());
    let l = std::fs::read_dir("/proc")
        .unwrap()
        .flatten()
        .map(|e| e.path());
    l.filter(|p| {
        let t = std::fs::read_to_string(p.join("status")).unwrap_or_default();
        t.starts_with(&format!("Name:\t{name}\n")) && t.contains(&me)
    })
    .collect()
}

#[test]
fn foyer_looks_a_game_up_through_the_part_and_without_it() {
    let t = tempfile::tempdir().unwrap();
    let (at, asked) = page();
    // SAFETY: the only test here, and nothing else runs yet that reads the environment
    unsafe {
        std::env::set_var("XDG_DATA_HOME", t.path());
        std::env::set_var("LGUI_FIXTURE", t.path());
        std::env::set_var("LCO_EXT_TEST_MODE", "1");
        std::env::set_var("LCO_EXT_NET_OVERRIDE", format!("www.protondb.com={at}"));
    }
    let (say, heard) = mpsc::channel();
    let say = Mutex::new(say);
    lco_details::client::listen(move |r| {
        let _ = say.lock().unwrap().send(r);
    });
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    let dir = t.path().join("facts");
    let roots = disk::Roots {
        home: dir.clone(),
        configs: dir.join("games"),
    };
    let f = Facts::new(dir.clone(), roots, dir.join("keys"), false, move |s| {
        let _ = tx.lock().unwrap().send(s);
    });
    let look = || {
        let g = game("k", "The Hunt", "", "steam", "steam", "7");
        let place = disk::Place {
            key: "k".into(),
            ..disk::Place::default()
        };
        f.ask(g, place, vec![], true);
        let mut last = None;
        loop {
            match rx.recv_timeout(Duration::from_secs(60)).expect("an answer") {
                Said::Meta { meta, .. } => last = Some(meta),
                Said::Done { .. } => break,
                _ => {}
            }
        }
        let m = last.expect("facts");
        m.fields["protondb_tier"].value.clone()
    };
    let times = || {
        let l = std::mem::take(&mut *asked.lock().unwrap());
        l.iter().filter(|p| p.contains("summaries")).count()
    };

    // what is built in: no program is started, and what is known is not asked for again
    assert_eq!((look(), times()), (json!("gold"), 1));
    assert_eq!((look(), times()), (json!("gold"), 0));
    assert!(children("foyer-details").is_empty());

    // an update while Foyer runs: used at once, and what the older one read is read again
    let real = std::fs::read(env!("CARGO_BIN_EXE_foyer-details")).unwrap();
    install(t.path(), "9.0.1", &real);
    assert_eq!((look(), times()), (json!("gold"), 1));
    assert_eq!(heard.recv_timeout(Duration::from_secs(5)), Ok(Ok(())));
    let l = children("foyer-details");
    assert_eq!(l.len(), 1, "{l:?}");
    let m = std::fs::read_to_string(l[0].join("smaps_rollup")).unwrap_or_default();
    for l in m
        .lines()
        .filter(|l| l.starts_with("Pss:") || l.starts_with("Rss:"))
    {
        println!("the program's memory: {l}");
    }

    // one that is broken: the game is looked up all the same, and it is heard
    install(t.path(), "9.0.2", b"#!/bin/sh\nexit 1\n");
    assert_eq!((look(), times()), (json!("gold"), 1));
    let e = heard.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(e.unwrap_err().contains("ended at once"));
    // the one before is no longer needed
    std::thread::sleep(Duration::from_millis(300));
    assert!(children("foyer-details").is_empty());
}
