use super::*;
use lco_ext::broker::{WireReq, WireResp};
use serde_json::json;
use std::sync::mpsc;
use std::time::Duration;

struct Stub(Mutex<Vec<String>>);

/// The music of a whole library, really looked for: `LCO_TUNES_DIR=<a folder> cargo test -- --ignored themes_of_all`.
#[test]
#[ignore]
fn themes_of_all_games_really() {
    let dir = PathBuf::from(std::env::var("LCO_TUNES_DIR").expect("a folder"));
    let roots = disk::Roots {
        home: dir.clone(),
        configs: dir.join("games"),
    };
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    let f = Facts::new(dir.clone(), roots, dir.join("keys"), false, move |t| {
        if let Said::Tune { key, file } = t {
            let _ = tx.lock().expect("it").send((key, file));
        }
    });
    // the last one shares its name with an older game
    let names = [
        ("Celeste", None),
        ("Hollow Knight", None),
        ("Twisted Metal", Some(2012)),
    ];
    let games = names.iter().enumerate().map(|(i, (n, year))| {
        let k = i.to_string();
        (
            GameRef {
                year: *year,
                ..game(&k, n, "", "linux", "", "")
            },
            disk::Place {
                key: k,
                ..Default::default()
            },
        )
    });
    f.tunes_all(games.collect(), true, StandIn::No);
    let mut got = vec![];
    while let Ok(t) = rx.recv_timeout(Duration::from_secs(240)) {
        got.push(t);
        if got.len() == names.len() {
            break;
        }
    }
    assert_eq!(got.len(), names.len());
    assert!(got.iter().all(|(_, f)| {
        f.as_ref()
            .is_some_and(|f| f.starts_with(dir.join("media/tunes")))
    }));
}

/// The Xbox store's trailer of a game and its sound, really fetched while YouTube rests:
/// `LCO_TUNES_DIR=<a folder> cargo test -- --ignored trailers_of_the_xbox_store`.
#[test]
#[ignore]
fn trailers_of_the_xbox_store_really() {
    let dir = PathBuf::from(std::env::var("LCO_TUNES_DIR").expect("a folder"));
    let roots = disk::Roots {
        home: dir.clone(),
        configs: dir.join("games"),
    };
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    let f = Facts::new(dir.clone(), roots, dir.join("keys"), false, move |t| {
        let _ = tx.lock().expect("it").send(t);
    });
    f.xbox(true);
    tube::refused(&dir.join("media"));
    for name in ["Grand Theft Auto VI", "Tropico 6"] {
        let g = game(name, name, "", "wine", "", "");
        let place = disk::Place {
            key: name.into(),
            ..Default::default()
        };
        f.tune(g.clone(), place.clone(), true, StandIn::Ask);
        let wait = Duration::from_secs(120);
        let tune = loop {
            if let Said::Tune { file, .. } = rx.recv_timeout(wait).expect("a sound") {
                break file.expect("a sound");
            }
        };
        // Tropico 6 is on Steam too: its own trailers are the first there
        f.ask(g, place, vec![], true);
        let films = loop {
            if let Said::Meta { meta, done, .. } = rx.recv_timeout(wait).expect("facts")
                && done
            {
                break crate::page::trailers(&meta);
            }
        };
        println!("{name}: {tune:?}\n  {films:#?}");
        f.fetch(
            vec![Want::Video {
                url: films[0].clone(),
            }],
            true,
        );
        loop {
            if let Said::Video { url, file } = rx.recv_timeout(wait).expect("a trailer")
                && url == films[0]
            {
                println!("  {:?}", file.expect("a trailer"));
                break;
            }
        }
    }
}

fn png() -> Vec<u8> {
    let mut b = std::io::Cursor::new(vec![]);
    image::RgbImage::from_pixel(400, 200, image::Rgb([9, 90, 9]))
        .write_to(&mut b, image::ImageFormat::Png)
        .expect("a picture");
    b.into_inner()
}

impl Transport for Stub {
    fn send(&self, r: &WireReq) -> Result<WireResp, String> {
        let u = r.url.to_string();
        self.0.lock().expect("it").push(u.clone());
        let body = if u.contains("GetItems") {
            json!({"response": {"store_items": [{"success": 1,
                "basic_info": {"short_description": "A &quot;Hunt&quot;", "publishers": [{"name": "Pub"}],
                    "developers": [{"name": "Dev"}], "franchises": [{"name": "Series"}]},
                "release": {"original_release_date": 0, "steam_release_date": 1_645_744_078},
                "reviews": {"summary_filtered": {"review_count": 838_878, "percent_positive": 93, "review_score_label": "Very Positive"}},
                "platforms": {"steam_deck_compat_category": 3},
                "screenshots": {"all_ages_screenshots": [{"filename": "steam/apps/7/ss_a.jpg?t=1"}, {"filename": "../x.jpg"}]},
                "trailers": {"highlights": [{"microtrailer": [{"filename": "7/m.mp4?t=1"}, {"filename": "7/m.webm?t=1"}],
                    "adaptive_trailers": [{"encoding": "dash_av1", "cdn_path": "7/a/dash_av1.mpd?t=1"},
                        {"encoding": "hls_h264", "cdn_path": "7/a/hls_264_master.m3u8?t=1"}]}]}
            }]}})
        } else if u.contains("appdetails") {
            json!({"7": {"success": true, "data": {"genres": [{"description": "RPG"}], "achievements": {"total": 42},
                "controller_support": "full", "metacritic": {"score": 94}}}})
        } else if u.contains("protondb") {
            json!({"tier": "gold", "total": 1200})
        } else if u.contains("AreWeAntiCheatYet") {
            json!([{"status": "Supported", "storeIds": {"steam": "7"}, "anticheats": ["Easy Anti-Cheat"]}])
        } else if u.contains("NumberOfCurrentPlayers") {
            json!({"response": {"player_count": 51_234, "result": 1}})
        } else if u.contains("ajaxgetpartnerevents") {
            json!({"success": 1, "events": [{"gid": "5", "event_type": 12, "votes_up": 30, "announcement_body":
                {"headline": "Patch", "body": "Fixes", "posttime": 1_700_000_000, "clanid": "7"}}]})
        } else if u.contains("storesearch") {
            json!({"items": [{"id": 8, "name": "The Hunt: Season Pass"}, {"id": 7, "name": "The Hunt™"}]})
        } else if u.contains("oauth2/token") {
            if String::from_utf8_lossy(&r.body).contains("bad") {
                return Ok(WireResp {
                    status: 400,
                    headers: vec![],
                    body: vec![],
                });
            }
            json!({"access_token": "abc", "expires_in": 5_000_000})
        } else if u.contains("igdb.com/v4/game_time_to_beats") {
            // what 12 people told of Grand Theft Auto VI
            json!([{"id": 9, "hastily": 3_013_920, "normally": 13_239_360, "completely": 649_080}])
        } else if u.contains("igdb.com/v4/games") {
            let g = |id: u32, name: &str| {
                json!({"id": id, "name": name, "summary": "Two men.", "first_release_date": 1_204_675_200,
                "involved_companies": [{"company": {"name": "Dev"}, "developer": true}, {"company": {"name": "Pub"}, "publisher": true}],
                "screenshots": [{"image_id": "sc1"}, {"image_id": "../x"}], "artworks": [{"image_id": "ar1"}],
                "videos": [{"name": "Gameplay", "video_id": "AAAAAAAAAAA"}, {"name": "Launch Trailer", "video_id": "BBBBBBBBBBB"}, {"video_id": "../x"}],
                "external_games": [{"external_game_source": 36, "uid": "201930"}, {"external_game_source": 36, "uid": "UP9000-CUSA00900_00-X"}],
                "aggregated_rating": 72.6, "aggregated_rating_count": 8})
            };
            json!([g(1, "Old Army: The 40th Day"), g(2, "Old Army")])
        } else if u.contains("gamingbolt.com/tag/old-army/") {
            return Ok(WireResp {
                status: 200,
                headers: vec![],
                body: b"<rss><channel><item><title>Old Army gets a sequel</title><link>https://gamingbolt.com/a</link>\
                    <pubDate>Fri, 06 Nov 2026 15:44:35 +0000</pubDate><description>Old Army is back.</description></item></channel></rss>"
                    .to_vec(),
            });
        } else if u.contains("autosuggest") {
            let p = |id: &str, t: &str| json!({"ProductId": id, "Title": t});
            json!({"Results": [{"Products": [p("9AAAAAAAAAA1", "Lone Box"), p("9AAAAAAAAAA2", "Lone Box: Season Pass"),
                p("9AAAAAAAAAA3", "Lone Box™"), p("../x", "Lone Box")]}]})
        } else if u.contains("v7.0/products?bigIds=9AAAAAAAAAA1,9AAAAAAAAAA3&") {
            let v = |c: &str, h: &str| json!({"Caption": c, "HLS": h, "VideoPurpose": "trailer"});
            let new = "https://cdn.trailers.xboxservices.com/trailers/0/xbox";
            json!({"Products": [{"LocalizedProperties": [{"CMSVideos": [v("Gameplay", &format!("{new}/1/manifest.m3u8")),
                v("Launch Trailer", &format!("{new}/2/manifest.m3u8")), v("Elsewhere", "https://example.com/a.m3u8")]}]},
                {"LocalizedProperties": [{"CMSVideos": [v("Old Trailer", "https://cdn-dynmedia-1.microsoft.com/is/a-AVS.m3u8")]}]},
                {"LocalizedProperties": []}]})
        } else if u.contains("ss_a") {
            return Ok(WireResp {
                status: 200,
                headers: vec![],
                body: png(),
            });
        } else {
            return Ok(WireResp {
                status: 404,
                headers: vec![],
                body: vec![],
            });
        };
        Ok(WireResp {
            status: 200,
            headers: vec![],
            body: body.to_string().into_bytes(),
        })
    }
}

struct World {
    dir: PathBuf,
    stub: Arc<Stub>,
    rx: mpsc::Receiver<Said>,
    facts: Facts,
}
fn world(n: &str) -> World {
    let dir = std::env::temp_dir().join(format!("lco-nxe-facts-{n}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let stub = Arc::new(Stub(Mutex::default()));
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    let facts = Facts::with(
        dir.clone(),
        disk::Roots {
            home: dir.join("home"),
            configs: dir.join("games"),
        },
        dir.join("no-keys"),
        stub.clone(),
        true,
        false,
        move |s| {
            let _ = tx.lock().expect("it").send(s);
        },
    );
    World {
        dir,
        stub,
        rx,
        facts,
    }
}
impl World {
    /// until `end` says so
    fn until(&self, end: impl Fn(&Said) -> bool) -> Vec<Said> {
        let mut v = vec![];
        loop {
            let s = self
                .rx
                .recv_timeout(Duration::from_secs(20))
                .expect("an answer");
            let e = end(&s);
            v.push(s);
            if e {
                return v;
            }
        }
    }
    fn asked(&self) -> Vec<String> {
        std::mem::take(&mut self.stub.0.lock().expect("it"))
    }
    fn ask(&self, g: &GameRef, online: bool) -> (GameMeta, Option<u64>, Vec<news::Item>) {
        let p = disk::Place {
            key: g.key.clone(),
            ..disk::Place::default()
        };
        self.facts.ask(g.clone(), p, vec![], online);
        let (mut m, mut n, mut l) = (GameMeta::default(), None, vec![]);
        for s in self.until(|s| matches!(s, Said::Done { .. })) {
            match s {
                Said::Meta { meta, .. } => m = *meta,
                Said::Live { players, news, .. } => {
                    n = players.or(n);
                    l = news;
                }
                _ => {}
            }
        }
        (m, n, l)
    }
}
impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The year its theme is looked for with
#[test]
fn the_year_of_a_game_is_lutris_or_the_one_told() {
    let w = world("year");
    let info: &Info = &w.facts.kept.known;
    let go = AtomicBool::new(false);
    let g = game("k1", "The Hunt", "the-hunt", "steam", "steam", "7");
    // Lutris knows it: nobody is asked
    let dated = GameRef {
        year: Some(2012),
        ..g.clone()
    };
    assert_eq!(info.year(&dated, true, &go), Some(2012));
    // nothing is known yet, and nobody may be asked
    assert_eq!(info.year(&g, false, &go), None);
    assert!(w.asked().is_empty());
    assert_eq!(info.year(&g, true, &go), Some(2022));
    assert!(!w.asked().is_empty());
    // it is kept
    assert_eq!(info.year(&g, true, &go), Some(2022));
    assert_eq!(info.year(&g, false, &go), Some(2022));
    assert!(w.asked().is_empty());
}

#[test]
fn a_game_of_steam_is_known_from_all_sides() {
    let w = world("steam");
    let g = game("k1", "The Hunt", "the-hunt", "steam", "steam", "7");
    // not allowed: nobody is asked
    let (m, ..) = w.ask(&g, false);
    assert!(m.fields.is_empty() && w.asked().is_empty());

    let (m, n, l) = w.ask(&g, true);
    let show = |f: &str| {
        m.fields
            .get(f)
            .map(|f| f.display.clone())
            .unwrap_or_default()
    };
    assert_eq!(show("short_description"), "A \"Hunt\"");
    assert_eq!(show("developer"), "Dev");
    assert_eq!(show("franchise"), "Series");
    assert_eq!(m.fields["release_date"].value, json!("2022-02-24"));
    let second = |f: &str| m.fields[f].secondary.clone().unwrap_or_default();
    assert_eq!(second("x.steam.review"), "Very Positive, 838,878 reviews");
    assert_eq!(m.fields["protondb_tier"].value, json!("gold"));
    assert_eq!(second("protondb_tier"), "1,200 reports");
    assert_eq!(m.fields["x.steam.deck"].value, json!("Verified"));
    assert_eq!(m.fields["x.steam.achievements"].value, json!(42));
    assert_eq!(m.fields["x.steam.metacritic"].value, json!(94.0));
    assert_eq!(m.fields["x.anticheat.status"].value, json!("Supported"));
    assert_eq!(second("x.anticheat.status"), "Easy Anti-Cheat");
    let url = |r: &str| {
        m.media[r]
            .iter()
            .map(|i| i.media["url"].as_str().unwrap_or("").to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        url("trailer"),
        [
            "https://video.akamai.steamstatic.com/store_trailers/7/a/hls_264_master.m3u8?t=1",
            "https://video.akamai.steamstatic.com/store_trailers/7/m.webm?t=1"
        ]
    );
    let shots = url("screenshot");
    assert_eq!(
        large(&shots[0]),
        "https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/7/ss_a.jpg"
    );
    assert_eq!(
        large("https://images.igdb.com/igdb/image/upload/t_1080p/sc1.jpg"),
        "https://images.igdb.com/igdb/image/upload/t_1080p/sc1.jpg"
    );
    assert_eq!(
        shots,
        ["https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/7/ss_a.1920x1080.jpg"]
    );
    assert_eq!((n, l.len(), l[0].hot), (Some(51_234), 1, true));
    let asked = w.asked();
    assert!(asked.iter().all(|u| u.starts_with("https://")));
    // the slow one is waited for last
    let at = |t: &str| asked.iter().position(|u| u.contains(t)).expect(t);
    assert!(at("wikidata") > at("ajaxgetpartnerevents"));
    assert_eq!(asked.iter().filter(|u| u.contains("GetItems")).count(), 1);

    // asked again: all of it is known, and nobody is bothered
    let (m, n, l) = w.ask(&g, true);
    assert_eq!((m.fields.len() > 8, n, l.len()), (true, Some(51_234), 1));
    assert_eq!(w.asked(), Vec::<String>::new());
    // and it is there without the net, but nobody claims to know who plays
    let (m, n, l) = w.ask(&g, false);
    assert_eq!((m.fields.len() > 8, n, l.len()), (true, None, 1));

    w.facts.fetch(
        vec![
            Want::Picture {
                url: small(&shots[0]),
                w: 100,
                h: 100,
            },
            Want::Video {
                url: url("trailer")[0].clone(),
            },
        ],
        true,
    );
    // each comes when it is there
    let left = std::cell::Cell::new(2);
    let v = w.until(|s| {
        if matches!(s, Said::Picture { .. } | Said::Video { .. }) {
            left.set(left.get() - 1);
        }
        left.get() == 0
    });
    let size = v.iter().find_map(|s| match s {
        Said::Picture {
            picture: Some(p), ..
        } => Some((p.width(), p.height())),
        _ => None,
    });
    assert_eq!(size, Some((100, 50)));
    assert!(w.asked().iter().any(|u| u.contains("ss_a.600x338.jpg")));
    // what cannot be had is said, too
    let none = |s: &Said| matches!(s, Said::Video { file: None, .. });
    assert!(v.iter().any(none));
    w.facts.fetch(
        vec![Want::Picture {
            url: small(&shots[0]),
            w: 100,
            h: 100,
        }],
        false,
    );
    let v = w.until(|s| matches!(s, Said::Picture { .. }));
    assert!(matches!(
        v.last(),
        Some(Said::Picture {
            picture: Some(_),
            ..
        })
    ));
    assert!(w.asked().is_empty());
}

#[test]
fn a_game_without_a_number_is_found_by_its_name() {
    let w = world("name");
    // a shortcut's own number says nothing
    let g = game("k2", "The Hunt", "", "wine", "", "");
    let (m, n, _) = w.ask(&g, true);
    assert_eq!(m.ids.get("steam_appid").map(String::as_str), Some("7"));
    assert!(m.fields.contains_key("short_description"));
    assert_eq!(n, Some(51_234));
    let g = game("k3", "Another", "", "steam", "steam", "3456789012");
    assert!(g.ids.is_empty());
    let (m, n, l) = w.ask(&g, true);
    assert!(m.fields.is_empty() && n.is_none() && l.is_empty());
}

#[test]
fn igdb_and_the_papers_know_what_steam_does_not() {
    let w = world("igdb");
    let g = game("k4", "Old Army", "", "wine", "", "");
    let keys = w.dir.join("no-keys");
    // without keys there is the news alone
    let (m, n, l) = w.ask(&g, true);
    assert!(!m.fields.contains_key("publisher") && n.is_none());
    assert!(w.asked().iter().all(|u| !u.contains("igdb")));
    assert_eq!(l.len(), 1);
    assert_eq!(l[0].source, "GamingBolt");
    assert!(feeds::outside(&l[0]));

    sources::keep_key(&keys, "client_id", "bad").expect("kept");
    assert_eq!(sources::secrets(&keys), None);
    sources::keep_key(&keys, "client_secret", "s3").expect("kept");
    let mode = std::os::unix::fs::PermissionsExt::mode(
        &std::fs::metadata(&keys).expect("a file").permissions(),
    );
    assert_eq!(mode & 0o777, 0o600);
    // nobody is asked while that is off
    assert!(!w.facts.check_keys(false));
    assert!(w.facts.check_keys(true));
    w.until(|s| matches!(s, Said::Keys(Some(false))));
    sources::keep_key(&keys, "client_id", "good").expect("kept");
    assert!(w.facts.check_keys(true));
    w.until(|s| matches!(s, Said::Keys(Some(true))));

    let (m, _, l) = w.ask(&g, true);
    let show = |f: &str| m.fields.get(f).map(|f| f.display.clone());
    assert_eq!(show("publisher").as_deref(), Some("Pub"));
    assert_eq!(show("developer").as_deref(), Some("Dev"));
    assert_eq!(m.fields["release_date"].value, json!("2008-03-05"));
    let r = &m.fields["x.igdb.rating"];
    assert_eq!(r.secondary.as_deref(), Some("Critics, 8 reviews"));
    assert_eq!(r.source, "igdb");
    let shots: Vec<&str> = m.media["screenshot"]
        .iter()
        .filter_map(|i| i.media["url"].as_str())
        .collect();
    let at = "https://images.igdb.com/igdb/image/upload/t_1080p";
    assert_eq!(shots, [format!("{at}/sc1.jpg"), format!("{at}/ar1.jpg")]);
    let films: Vec<&str> = m.media["trailer"]
        .iter()
        .filter_map(|i| i.media["url"].as_str())
        .collect();
    assert_eq!(
        films,
        [
            "https://www.youtube.com/watch?v=BBBBBBBBBBB",
            "https://www.youtube.com/watch?v=AAAAAAAAAAA",
        ]
    );
    assert_eq!(l.len(), 1);
    // of its times only the one that can be true, from the net and from the cache alike
    let (kept, ..) = w.ask(&g, false);
    for m in [&m, &kept] {
        assert!(!m.fields.contains_key("hltb_main") && !m.fields.contains_key("hltb_plus"));
        assert_eq!(m.fields["hltb_complete"].value, json!(649_080));
    }

    sources::keep_key(&keys, "client_id", "").expect("kept");
    assert_eq!(sources::secrets(&keys), None);
}

#[test]
fn the_xbox_store_has_trailers_of_games_steam_does_not_have() {
    let w = world("xbox");
    let g = game("1", "Lone Box", "lone-box", "wine", "", "");
    // not before the user lets it be asked
    let (m, ..) = w.ask(&g, true);
    assert!(crate::page::trailers(&m).is_empty());
    assert!(!w.asked().iter().any(|u| u.contains("microsoft")));
    w.facts.xbox(true);
    // and not without Online details
    w.ask(&g, false);
    assert_eq!(w.asked(), Vec::<String>::new());
    let (m, ..) = w.ask(&g, true);
    let at = "https://cdn.trailers.xboxservices.com/trailers";
    assert_eq!(
        crate::page::trailers(&m),
        [
            format!("{at}/0/xbox/2/manifest.m3u8"),
            format!("{at}/00000000-0000-0000-0000-000000000000/is/a-AVS.m3u8"),
            format!("{at}/0/xbox/1/manifest.m3u8"),
        ]
    );
    // it is kept, and gone as soon as the store may not be asked
    let l = w.asked();
    assert_eq!(l.iter().filter(|u| u.contains("microsoft")).count(), 2);
    let (m, ..) = w.ask(&g, false);
    assert_eq!(crate::page::trailers(&m).len(), 3);
    w.facts.xbox(false);
    let (m, ..) = w.ask(&g, false);
    assert!(crate::page::trailers(&m).is_empty());
    // a game of Steam has Steam's
    w.facts.xbox(true);
    w.ask(
        &game("2", "The Hunt", "the-hunt", "steam", "steam", "7"),
        true,
    );
    assert!(!w.asked().iter().any(|u| u.contains("microsoft")));
}
#[test]
fn a_desk_keeps_the_newest_letter() {
    let (tx, rx) = mpsc::channel();
    let (go, wait) = mpsc::channel::<()>();
    let (begin, begun) = mpsc::channel();
    let d = Desk::new("test", move |j: u32, stop: &AtomicBool| {
        let _ = begin.send(());
        let _ = wait.recv_timeout(Duration::from_secs(20));
        let _ = tx.send((j, stop.load(SeqCst)));
    });
    d.put(1);
    begun.recv_timeout(Duration::from_secs(20)).expect("begun");
    d.put(2);
    d.put(3);
    go.send(()).expect("sent");
    go.send(()).expect("sent");
    let next = || rx.recv_timeout(Duration::from_secs(20)).expect("an answer");
    assert_eq!((next(), next()), ((1, true), (3, false)));
}
