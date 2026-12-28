use super::*;
use lco_ext::broker::{Transport, WireReq, WireResp};
use serde_json::json;
use std::sync::{Arc, Mutex};

fn post(id: &str, kind: &str) -> Value {
    json!({"id": id, "slug": format!("{id}-a-title"), "title": format!("Intro {id}"), "type": kind,
        "user": {"steam_name": "Maker"}, "video": format!("{VIDEOS}abc{id}.webm"),
        "thumbnail": format!("{PICTURES}p{id}.png"), "video_duration": 9, "likes": 3, "downloads": 40,
        "created_at": "2022-10-08T09:51:04.000000Z"})
}

#[test]
fn only_startup_intros_of_its_own_server() {
    let mut bad_video = post("B1", "boot_video");
    bad_video["video"] = json!("https://evil.example/x.webm");
    let mut up = post("B2", "boot_video");
    up["video"] = json!(format!("{VIDEOS}../../x.webm"));
    let mut odd_id = post("x", "boot_video");
    odd_id["id"] = json!("../etc");
    let mut no_pic = post("B3", "boot_video");
    no_pic["thumbnail"] = json!("http://cdn.steamdeckrepo.com/thumbnails/a.png");
    let mut loud = post("B4", "boot_video");
    loud["title"] = json!("  A\u{202e}gnol \n\t title\u{0007} ");
    let list = json!({"posts": [post("A1", "boot_video"), post("S1", "suspend_video"), bad_video, up, odd_id, no_pic, loud,
        post("A1", "boot_video"), {"id": 5}], "last_cached_at": "x"});
    let l = parse(list.to_string().as_bytes()).expect("a list");
    let ids: Vec<&str> = l.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["A1", "B3", "B4"]);
    assert_eq!(l[0].page, format!("{PAGES}A1-a-title"));
    assert_eq!(
        (l[0].secs, l[0].downloads, l[0].made.as_str()),
        (9, 40, "2022-10-08")
    );
    assert_eq!(l[1].picture, "");
    assert_eq!(l[2].title, "Agnol title");
    assert!(parse(b"[1, 2]").is_err());
    assert!(parse(b"not json").is_err());
}

#[test]
fn sorted_found_and_picked() {
    let mk = |id: &str, d: u64, likes: u64, made: &str| Post {
        id: id.into(),
        title: format!("Title {id}"),
        by: "Maker".into(),
        video: String::new(),
        picture: String::new(),
        page: String::new(),
        secs: 5,
        likes,
        downloads: d,
        made: made.into(),
    };
    let mut l = vec![
        mk("a", 1, 9, "2023-01-01"),
        mk("b", 5, 1, "2024-01-01"),
        mk("c", 3, 5, "2022-01-01"),
    ];
    sort(&mut l, "popular");
    assert_eq!(l.iter().map(|p| &*p.id).collect::<String>(), "bca");
    sort(&mut l, "liked");
    assert_eq!(l.iter().map(|p| &*p.id).collect::<String>(), "acb");
    sort(&mut l, "new");
    assert_eq!(l.iter().map(|p| &*p.id).collect::<String>(), "bac");
    assert_eq!(find(&l, "title C").len(), 1);
    assert_eq!(find(&l, "maker").len(), 3);
    assert_eq!(find(&l, "").len(), 3);
    let i = |id: &str| Intro {
        id: id.into(),
        title: id.into(),
        by: String::new(),
        page: String::new(),
        secs: 1.0,
        sound: false,
        dir: PathBuf::new(),
    };
    let mine = [i("x"), i("y")];
    assert_eq!(pick(&mine, "one", "y", 0).map(|i| &*i.id), Some("y"));
    assert_eq!(pick(&mine, "one", "gone", 0).map(|i| &*i.id), Some("x"));
    assert_eq!(pick(&mine, "shuffle", "", 3).map(|i| &*i.id), Some("y"));
    assert_eq!(pick(&mine, "off", "y", 3), None);
    assert_eq!(pick(&[], "shuffle", "", 3), None);
}

/// answers from files instead of the site, and says what was asked
struct Stub(Vec<(String, Vec<u8>)>, Mutex<Vec<String>>);
impl Transport for Stub {
    fn send(&self, r: &WireReq) -> Result<WireResp, String> {
        let u = r.url.to_string();
        self.1.lock().expect("it").push(u.clone());
        let (status, body) = self
            .0
            .iter()
            .find(|x| x.0 == u)
            .map_or((404, vec![]), |x| (200, x.1.clone()));
        Ok(WireResp {
            status,
            headers: vec![],
            body,
        })
    }
}

fn has_ffmpeg() -> bool {
    Command::new("ffmpeg")
        .arg("-version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

#[test]
fn taken_in_kept_and_removed() {
    let tmp = std::env::temp_dir().join(format!("lco-intros-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    if !has_ffmpeg() {
        return;
    }
    std::fs::create_dir_all(&tmp).expect("a folder");
    // a tiny intro with sound, made here
    let src = tmp.join("src.webm");
    let made = Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "color=blue:s=64x36:d=0.6:r=10",
            "-f",
            "lavfi",
        ])
        .args([
            "-i",
            "sine=f=440:d=0.6",
            "-shortest",
            "-c:v",
            "libvpx-vp9",
            "-c:a",
            "libopus",
        ])
        .arg(&src)
        .status();
    assert!(made.is_ok_and(|s| s.success()), "ffmpeg makes a webm");
    let video = std::fs::read(&src).expect("it");
    let mut png = vec![];
    image::DynamicImage::new_rgb8(8, 5)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .expect("a png");
    let p = post_of(&post("Z9", "boot_video")).expect("a post");
    let list = json!({"posts": [post("Z9", "boot_video")]})
        .to_string()
        .into_bytes();
    let stub = Arc::new(Stub(
        vec![
            (LIST.into(), list),
            (p.video.clone(), video),
            (p.picture.clone(), png),
        ],
        Mutex::default(),
    ));
    let net = Net::new(stub.clone());
    // the list: fetched once, then kept
    let cache = tmp.join("cache");
    assert_eq!(
        catalogue(&cache, Some(&net)).expect("the list"),
        vec![p.clone()]
    );
    assert_eq!(
        catalogue(&cache, Some(&net)).expect("kept"),
        vec![p.clone()]
    );
    assert_eq!(catalogue(&cache, None).expect("kept"), vec![p.clone()]);
    assert_eq!(
        stub.1
            .lock()
            .expect("it")
            .iter()
            .filter(|u| *u == LIST)
            .count(),
        1
    );
    // taken in
    let root = tmp.join("intros");
    let i = take(&root, &net, &p).expect("taken in");
    assert!(i.sound && i.secs > 0.3 && i.secs < 1.0, "{i:?}");
    assert!(i.video().is_file() && i.sound_file().is_some() && i.picture().is_some());
    assert_eq!(installed(&root), vec![i.clone()]);
    assert!(
        !std::fs::read_dir(&root)
            .expect("it")
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with('.'))
    );
    // not a webm: nothing is left
    let mut bad = p.clone();
    bad.id = "Q1".into();
    bad.video = format!("{VIDEOS}missing.webm");
    assert!(take(&root, &net, &bad).is_err());
    bad.video = "https://cdn.steamdeckrepo.com/videos/../x.webm".into();
    assert!(take(&root, &net, &bad).is_err());
    assert_eq!(installed(&root).len(), 1);
    assert!(remove(&root, "../intros").is_err());
    remove(&root, "Z9").expect("removed");
    assert!(installed(&root).is_empty());
    let _ = std::fs::remove_dir_all(&tmp);
}
