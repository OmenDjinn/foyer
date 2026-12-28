//! Media: allowlisted download, content checks, hash storage, local files.

mod common;
use common::mock::{Mock, Resp};
use common::*;
use serde_json::json;

fn png(w: u32, h: u32) -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(w, h, image::Rgba([200, 30, 30, 255]));
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

/// ftyp, moov, mdat: the smallest mp4 the host accepts.
fn tiny_mp4() -> Vec<u8> {
    let mut v = vec![0, 0, 0, 24];
    v.extend_from_slice(b"ftypmp42\0\0\0\0mp42isom");
    v.extend_from_slice(&[0, 0, 0, 16]);
    v.extend_from_slice(b"moov");
    v.extend_from_slice(&[0u8; 8]);
    v.extend_from_slice(&[0, 0, 0, 24]);
    v.extend_from_slice(b"mdat");
    v.extend_from_slice(&[7u8; 16]);
    v
}

const PERMS: &str = "[permissions]\nnetwork = [\"img.example.test\"]\n";

fn media_env(m: &Mock, fs_read: Option<&str>) -> Env {
    media_env_with(m, fs_read, |_| {})
}

fn media_env_with(
    m: &Mock,
    fs_read: Option<&str>,
    tweak: impl FnOnce(&mut lco_ext::host::HostConfig),
) -> Env {
    let addr = m.addr;
    let e = env_with(move |c| {
        c.net_override.insert("img.example.test".into(), addr);
        c.net_override.insert("evil.example".into(), addr);
        tweak(c);
    });
    let mut perms = PERMS.to_string();
    if let Some(p) = fs_read {
        perms.push_str(&format!("fs_read = [\"{p}\"]\n"));
    }
    fake("t.media").tail(&perms).tail("[metadata]\nfields = [\"x.t.media.note\"]\nmedia = [\"cover\", \"manual\", \"trailer\"]\nrate_per_s = 20\n[[field]]\nid = \"note\"\nlabel = \"N\"\nkind = \"text\"").activate(&e);
    e
}

#[test]
fn a_good_image_is_checked_stored_by_hash_and_deduplicated() {
    let body = png(40, 60);
    let b2 = body.clone();
    let m = Mock::start(move |_| Resp {
        status: 200,
        headers: vec![],
        body: b2.clone(),
        delay: Default::default(),
    });
    let e = media_env(&m, None);
    let f = e
        .host
        .fetch_media(
            "t.media",
            "g1-1",
            "cover",
            0,
            &json!({"url": "https://img.example.test/c.png"}),
        )
        .unwrap();
    assert_eq!(
        (f.width, f.height, f.mime.as_str()),
        (Some(40), Some(60), "image/png")
    );
    assert!(f.path.exists() && f.path.starts_with(e.paths.media_dir()));
    assert_eq!(
        f.path.file_name().unwrap().to_str().unwrap(),
        format!("{}.png", f.sha256)
    );
    assert_eq!(std::fs::read(&f.path).unwrap(), body);
    // the same bytes for another game: one file
    let f2 = e
        .host
        .fetch_media(
            "t.media",
            "g1-2",
            "cover",
            0,
            &json!({"url": "https://img.example.test/other.png"}),
        )
        .unwrap();
    assert_eq!(f2.path, f.path);
    assert_eq!(std::fs::read_dir(e.paths.media_dir()).unwrap().count(), 1);
    // remembered per game, not mixed up
    let saved = e.host.saved_media("g1-1");
    assert_eq!(saved.len(), 1);
    assert_eq!(
        (saved[0].0.as_str(), saved[0].1, saved[0].2.as_str()),
        ("cover", 0, "t.media")
    );
    assert!(
        e.host.saved_media("g1-3").is_empty(),
        "no other game's art is substituted"
    );
}

#[test]
fn files_that_are_not_what_they_claim_or_do_not_decode_are_refused_and_not_stored() {
    let good = png(10, 10);
    let mut corrupt = good.clone();
    let n = corrupt.len();
    for b in &mut corrupt[n / 2..n - 8] {
        *b ^= 0xA5;
    }
    let wide = png(9000, 1);
    let big = {
        let mut v = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        v.resize(11 * 1024 * 1024, 0);
        v
    };
    let (c2, w2, b2) = (corrupt.clone(), wide.clone(), big.clone());
    let m = Mock::start(move |r| match r.path.as_str() {
        "/html" => Resp::ok("<!doctype html><html>not an image</html>"),
        "/corrupt" => Resp {
            status: 200,
            headers: vec![],
            body: c2.clone(),
            delay: Default::default(),
        },
        "/wide" => Resp {
            status: 200,
            headers: vec![],
            body: w2.clone(),
            delay: Default::default(),
        },
        "/big" => Resp {
            status: 200,
            headers: vec![],
            body: b2.clone(),
            delay: Default::default(),
        },
        "/404" => Resp::status(404, "nope"),
        "/pdf" => Resp::ok("%PDF-1.4 fake"),
        "/mp4" => Resp {
            status: 200,
            headers: vec![],
            body: tiny_mp4(),
            delay: Default::default(),
        },
        // the same file cut short, only a header, and a playlist
        "/mp4cut" => Resp {
            status: 200,
            headers: vec![],
            body: tiny_mp4()[..50].to_vec(),
            delay: Default::default(),
        },
        "/hls" => Resp::ok("#EXTM3U\n#EXT-X-VERSION:3\n#EXTINF:4,\nseg0.ts\n#EXT-X-ENDLIST\n"),
        _ => Resp::status(500, ""),
    });
    let e = media_env(&m, None);
    let f = |role: &str, p: &str| {
        e.host.fetch_media(
            "t.media",
            "g1-9",
            role,
            0,
            &json!({"url": format!("https://img.example.test{p}")}),
        )
    };
    assert!(f("cover", "/html").unwrap_err().contains("not an image"));
    let err = f("cover", "/corrupt").unwrap_err();
    assert!(
        err.contains("decode") || err.contains("cannot read"),
        "{err}"
    );
    assert!(f("cover", "/wide").unwrap_err().contains("9000x1"));
    assert!(f("cover", "/big").unwrap_err().contains("larger"));
    assert!(f("cover", "/404").unwrap_err().contains("404"));
    assert!(f("cover", "/pdf").unwrap_err().contains("must be an image"));
    assert!(f("manual", "/pdf").is_ok(), "a manual may be a PDF");
    assert!(f("manual", "/html").is_err());
    assert!(f("trailer", "/mp4").is_ok());
    assert!(
        f("trailer", "/mp4cut")
            .unwrap_err()
            .contains("complete mp4")
    );
    assert!(f("trailer", "/hls").unwrap_err().contains("HLS"));
    assert!(f("trailer", "/pdf").is_err());
    assert!(
        f("poster", "/pdf")
            .unwrap_err()
            .contains("not a media role")
    );
    // only the two accepted files exist, no temp files
    let names: Vec<String> = std::fs::read_dir(e.paths.media_dir())
        .unwrap()
        .flatten()
        .map(|e| e.file_name().into_string().unwrap())
        .collect();
    assert_eq!(names.len(), 2, "{names:?}");
    assert!(
        names
            .iter()
            .all(|n| n.ends_with(".pdf") || n.ends_with(".mp4"))
    );
}

#[test]
fn media_follow_the_network_allowlist_and_a_failure_never_replaces_a_good_file() {
    let body = png(8, 8);
    let b2 = body.clone();
    let m = Mock::start(move |r| {
        if r.path == "/ok.png" {
            Resp {
                status: 200,
                headers: vec![],
                body: b2.clone(),
                delay: Default::default(),
            }
        } else {
            Resp::status(500, "")
        }
    });
    let e = media_env(&m, None);
    let r = e.host.fetch_media(
        "t.media",
        "g1-5",
        "cover",
        0,
        &json!({"url": "https://evil.example/ok.png"}),
    );
    assert!(r.unwrap_err().contains("-32005"), "not in the network list");
    assert_eq!(m.count(), 0);
    assert!(
        e.host
            .fetch_media(
                "t.media",
                "g1-5",
                "cover",
                0,
                &json!({"url": "http://img.example.test/ok.png"})
            )
            .is_err()
    );
    e.host
        .fetch_media(
            "t.media",
            "g1-5",
            "cover",
            0,
            &json!({"url": "https://img.example.test/ok.png"}),
        )
        .unwrap();
    // a later refresh of the same slot fails: the good file stays
    assert!(
        e.host
            .fetch_media(
                "t.media",
                "g1-5",
                "cover",
                0,
                &json!({"url": "https://img.example.test/gone.png"})
            )
            .is_err()
    );
    let saved = e.host.saved_media("g1-5");
    assert_eq!(saved.len(), 1);
    assert_eq!(std::fs::read(&saved[0].3).unwrap(), body);
    // an error before any success is remembered as an error and is not listed
    assert!(
        e.host
            .fetch_media(
                "t.media",
                "g1-6",
                "cover",
                0,
                &json!({"url": "https://img.example.test/gone.png"})
            )
            .is_err()
    );
    assert!(e.host.saved_media("g1-6").is_empty());
}

#[test]
fn local_media_must_lie_inside_a_folder_the_extension_may_read() {
    let m = Mock::start(|_| Resp::status(500, ""));
    let root = tempfile::tempdir_in(scratch()).unwrap();
    let allowed = root.path().join("allowed");
    std::fs::create_dir_all(&allowed).unwrap();
    std::fs::write(allowed.join("a.png"), png(5, 5)).unwrap();
    std::fs::write(root.path().join("secret.png"), png(5, 5)).unwrap();
    std::os::unix::fs::symlink(root.path().join("secret.png"), allowed.join("link.png")).unwrap();
    let e = media_env(&m, Some(allowed.to_str().unwrap()));
    let f = |p: &str| {
        e.host
            .fetch_media("t.media", "g1-7", "cover", 0, &json!({"path": p}))
    };
    assert!(f(allowed.join("a.png").to_str().unwrap()).is_ok());
    assert!(
        f(root.path().join("secret.png").to_str().unwrap())
            .unwrap_err()
            .contains("not inside")
    );
    assert!(
        f(allowed.join("link.png").to_str().unwrap())
            .unwrap_err()
            .contains("not inside"),
        "a link out of the folder is refused"
    );
    assert!(
        f(&format!("{}/../secret.png", allowed.display()))
            .unwrap_err()
            .contains("not inside")
    );
    assert!(f("relative/a.png").unwrap_err().contains("not inside"));
    assert!(f("/etc/hostname").is_err());
}

/// A server that answers `/<n>.png` with a different png each.
fn pngs_by_path() -> Mock {
    Mock::start(|r| {
        let n: u32 = r
            .path
            .trim_matches(|c: char| !c.is_ascii_digit())
            .parse()
            .unwrap_or(1);
        Resp {
            status: 200,
            headers: vec![],
            body: png(10 + n, 10 + n),
            delay: Default::default(),
        }
    })
}

fn fetch(e: &Env, game: &str, n: u32) -> lco_ext::media::MediaFile {
    e.host
        .fetch_media(
            "t.media",
            game,
            "cover",
            0,
            &json!({"url": format!("https://img.example.test/{n}.png")}),
        )
        .unwrap()
}

#[test]
fn the_per_extension_media_cap_is_applied_when_a_file_is_stored() {
    let m = pngs_by_path();
    // sizes of three different pngs, to set the cap just under their sum
    let sizes: i64 = [1, 2, 3]
        .iter()
        .map(|n| png(10 + n, 10 + n).len() as i64)
        .sum();
    let e = media_env_with(&m, None, move |c| c.media_ext_max_bytes = sizes - 1);
    let a = fetch(&e, "g1", 1);
    let b = fetch(&e, "g2", 2);
    // a was used longest ago
    e.host.cache().media_touch(&a.sha256, 1);
    e.host.cache().media_touch(&b.sha256, 2);
    let c = fetch(&e, "g3", 3);
    assert!(!a.path.exists(), "the least recently used file went");
    assert!(b.path.exists() && c.path.exists());
    assert!(e.host.saved_media("g1").is_empty());
}

#[test]
fn the_total_media_cap_is_applied_by_housekeeping() {
    let m = pngs_by_path();
    let s1 = png(11, 11).len() as i64;
    let s2 = png(12, 12).len() as i64;
    let e = media_env_with(&m, None, move |c| c.media_total_max_bytes = s1 + s2 - 1);
    // files stored behind the host's back (as a crashed run could leave them over the cap)
    let dir = e.paths.media_dir();
    let a = lco_ext::media::store(&dir, e.host.cache(), "cover", &png(11, 11), 1).unwrap();
    let b = lco_ext::media::store(&dir, e.host.cache(), "cover", &png(12, 12), 2).unwrap();
    assert!(a.path.exists() && b.path.exists());
    e.host.housekeeping();
    assert!(!a.path.exists(), "the least recently used file went");
    assert!(b.path.exists());
}

#[test]
fn the_total_media_cap_holds_right_after_a_fetch() {
    // r2a-xd2-8: only housekeeping (start and daily) applied it, so the folder could sit over
    let m = pngs_by_path();
    let s1 = png(11, 11).len() as i64;
    let s2 = png(12, 12).len() as i64;
    let e = media_env_with(&m, None, move |c| c.media_total_max_bytes = s1 + s2 - 1);
    let a = fetch(&e, "g1", 1);
    e.host.cache().media_touch(&a.sha256, 1);
    let b = fetch(&e, "g2", 2);
    assert!(!a.path.exists(), "the older file went at once");
    assert!(b.path.exists(), "the one just stored stays");
}

#[test]
fn showing_a_saved_file_marks_it_as_used() {
    let m = pngs_by_path();
    let e = media_env(&m, None);
    let a = fetch(&e, "g1", 1);
    e.host.cache().media_touch(&a.sha256, 1000);
    assert_eq!(e.host.cache().media_last_used(&a.sha256), Some(1000));
    assert_eq!(e.host.saved_media("g1").len(), 1);
    let used = e.host.cache().media_last_used(&a.sha256).unwrap();
    assert!(used > 1_700_000_000, "last_used moved to now: {used}");
}

#[test]
fn many_threads_storing_the_same_bytes_all_succeed() {
    // r2a-xd2-9: the temp name was one per hash, so the second rename failed
    let d = tempfile::tempdir().unwrap();
    let c = lco_ext::cache::Cache::open_memory().unwrap();
    let bytes = png(40, 40);
    let mut fails = 0;
    std::thread::scope(|s| {
        let hs: Vec<_> = (0..8)
            .map(|_| {
                s.spawn(|| {
                    (0..30)
                        .filter(|_| {
                            // the finished file goes, so every round writes again
                            if let Ok(rd) = std::fs::read_dir(d.path()) {
                                for e in rd.flatten() {
                                    if e.file_name().to_string_lossy().ends_with(".png") {
                                        let _ = std::fs::remove_file(e.path());
                                    }
                                }
                            }
                            lco_ext::media::store(d.path(), &c, "cover", &bytes, 1).is_err()
                        })
                        .count()
                })
            })
            .collect();
        for h in hs {
            fails += h.join().unwrap();
        }
    });
    assert_eq!(fails, 0, "{fails} stores failed");
}

#[test]
fn a_file_stored_while_a_prune_runs_keeps_its_row() {
    // r2a-xd1-7-race, NEW-prune-media-race: the prune listed the folder first and read the rows
    // later, so a file stored in between had its row dropped as "file gone"
    let d = tempfile::tempdir().unwrap();
    let c = lco_ext::cache::Cache::open_memory().unwrap();
    let mut stored = None;
    let bytes = png(13, 13);
    c.prune_media_keeping_with(d.path(), 1 << 30, None, &mut || {
        stored = Some(lco_ext::media::store(d.path(), &c, "cover", &bytes, 5).unwrap());
    });
    let f = stored.expect("the hook ran");
    assert!(f.path.exists(), "the file stays");
    assert_eq!(c.media_last_used(&f.sha256), Some(5), "the row stays");
    // and a row whose file is really gone is still dropped
    std::fs::remove_file(&f.path).unwrap();
    c.prune_media(d.path(), 1 << 30);
    assert_eq!(
        c.media_last_used(&f.sha256),
        None,
        "a row without a file goes"
    );
}
