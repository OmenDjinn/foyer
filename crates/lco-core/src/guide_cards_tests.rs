use super::*;
use std::time::{Duration, UNIX_EPOCH};

fn facts(id: &str, can_stop: bool) -> RunningFacts {
    RunningFacts {
        uuid: format!("u-{id}"),
        id: id.into(),
        name: "Blue Harbor".into(),
        can_stop,
    }
}
fn ids(l: &[CardRow]) -> Vec<&str> {
    l.iter().map(|r| r.id.as_str()).collect()
}

#[test]
fn the_game_that_runs_says_how_long() {
    let g = facts("12", true);
    let line = |s: i64| playing(&g, Some(s), None).line;
    assert_eq!(line(20), "Just started");
    assert_eq!(line(12 * 60 + 5), "Playing for 12 min");
    assert_eq!(line(3600 + 12 * 60), "Playing for 1 h 12 min");
    let c = playing(&g, Some(1800), Some(62 * 3600 + 1800));
    assert_eq!(
        (c.head.as_str(), c.title.as_str(), c.text.as_str()),
        ("Playing now", "Blue Harbor", "63 h played in all")
    );
    assert_eq!(c.progress, -1.0);
    // nobody knows since when: nothing is said, and no total is made up
    let c = playing(&g, None, None);
    assert!(c.line.is_empty() && c.text.is_empty());
}

#[test]
fn its_rows_are_the_guides_own_and_its_page() {
    let c = playing(&facts("12", true), None, None);
    assert_eq!(ids(&c.rows), [guide::RESUME, OPEN_GAME, guide::QUIT_GAME]);
    assert_eq!(c.rows[0].label, "Return to game");
    assert_eq!(c.key, "12");
    // a game nobody knows has no page; one that may not be stopped has no Quit
    let c = playing(&facts("a-uuid", false), None, None);
    assert_eq!(ids(&c.rows), [guide::RESUME]);
    // an app is open, not played
    let c = playing(&facts("app:youtube", true), Some(120), Some(7200));
    assert_eq!(
        (c.head.as_str(), c.line.as_str(), c.text.as_str()),
        ("Open now", "Open for 2 min", "")
    );
    assert_eq!(ids(&c.rows), [guide::RESUME, guide::QUIT_GAME]);
    let words: Vec<_> = c.rows.iter().map(|r| r.label.as_str()).collect();
    assert_eq!(words, ["Return to app", "Close app"]);
}

#[test]
fn only_what_moves_is_a_download_card() {
    let r = |id: &str, state: State| Record {
        id: id.into(),
        name: format!("File {id}"),
        detail: "Blue Harbor \u{b7} Nexus Mods".into(),
        state,
        total: 1000 * 1024 * 1024,
        done: 410 * 1024 * 1024,
        speed: 5 * 1024 * 1024,
        ..Record::default()
    };
    let l = downloads(
        &[
            r("a", State::Waiting),
            r("b", State::Active),
            r("c", State::Paused),
            r("d", State::Active),
            r("e", State::Active),
        ],
        |_| unreachable!("they name no picture"),
    );
    assert_eq!(
        l.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(),
        ["download:b", "download:d"]
    );
    let c = &l[0];
    assert!((c.progress - 0.41).abs() < 0.001);
    assert_eq!(c.line, "5 MB/s \u{b7} about 2 min left");
    assert_eq!(
        c.text,
        "Blue Harbor \u{b7} Nexus Mods \u{b7} 410 MB of 1000 MB"
    );
    assert_eq!(ids(&c.rows), [OPEN_DOWNLOADS]);
    // a file without a name is named after its file, never by its address
    let l = downloads(
        &[Record {
            id: "x".into(),
            url: "https://host.example/dir/Big%20File.zip?key=secret".into(),
            state: State::Active,
            art: "12".into(),
            ..Record::default()
        }],
        |a| (Some(format!("/c/{a}.jpg").into()), None),
    );
    assert!(!l[0].title.contains("secret") && l[0].title.contains("File"));
    // and has the picture of what it names
    assert_eq!(l[0].picture.as_deref(), Some(Path::new("/c/12.jpg")));
}

#[test]
fn a_capture_card_opens_the_share_part() {
    let when = UNIX_EPOCH + Duration::from_secs(1_798_000_000);
    let c = Capture {
        path: "/x/a.mp4".into(),
        kind: Kind::Clip,
        game: "Blue Harbor".into(),
        when,
        len: Some(Duration::from_secs(30)),
        size: 1,
    };
    let k = capture(&c, when);
    assert_eq!(
        (k.title.as_str(), k.action.as_str()),
        ("Latest clip", OPEN_SHARE)
    );
    // a theme may show its wide picture for that capture in a list of them
    assert_eq!(k.capture, captures::id(&c));
    assert!(k.has_wide());
    assert!(
        k.line.starts_with("Today ") && k.line.ends_with("0:30"),
        "{}",
        k.line
    );
}

fn harbor_song(playing: bool) -> SongFact {
    SongFact {
        player: "Spotify".into(),
        title: "Low Tide".into(),
        artist: "The Example Band".into(),
        album: "Shorelines".into(),
        time: SongTime {
            playing,
            ..SongTime::default()
        },
        picture: Some("/x/cover.jpg".into()),
    }
}

#[test]
fn the_card_of_a_song_steers_the_player() {
    let c = song(harbor_song(true)).unwrap();
    assert_eq!((c.id.as_str(), c.kind.as_str()), (MUSIC, MUSIC));
    let words = |c: &Card| [&c.head, &c.title, &c.line, &c.text].map(String::clone);
    assert_eq!(
        words(&c),
        ["Spotify", "Low Tide", "The Example Band", "Shorelines"]
    );
    assert_eq!(ids(&c.rows), [MUSIC_TOGGLE, MUSIC_NEXT, MUSIC_PREVIOUS]);
    assert_eq!(
        (c.rows[0].label.as_str(), c.rows[0].icon.as_str()),
        ("Pause", "pause")
    );
    // it stands still: the same card says so, and A goes on
    let p = song(harbor_song(false)).unwrap();
    assert_eq!((p.id, p.head.as_str()), (c.id, "Spotify \u{b7} Paused"));
    assert_eq!(
        (p.rows[0].label.as_str(), p.rows[0].icon.as_str()),
        ("Play", "play")
    );
    // a single has the name of its song
    let single = SongFact {
        album: "Low Tide".into(),
        ..harbor_song(true)
    };
    assert_eq!(song(single).unwrap().text, "");
    // a player with nothing loaded has no card
    assert_eq!(song(SongFact::default()), None);
    // only these leave the guide where it is
    assert_eq!(music_id("music.next"), Some(MUSIC_NEXT));
    assert_eq!(music_id("music"), None);
}

#[test]
fn a_song_goes_on_by_itself() {
    let t = SongTime {
        at_ms: 30_000,
        seen_ms: 1_000_000,
        length_ms: 120_000,
        playing: true,
    };
    assert_eq!(t.part(1_000_000), 0.25);
    assert_eq!(t.part(1_030_000), 0.5);
    // the next song was not told of yet; and a clock that was put back
    assert_eq!(t.part(9_000_000), 1.0);
    assert_eq!(t.part(0), 0.25);
    let still = SongTime {
        playing: false,
        ..t
    };
    assert_eq!(still.part(1_030_000), 0.25);
    assert_eq!(SongTime::default().part(5), -1.0);
    // only the card of the song moves
    let f = CardsFile {
        cards: vec![
            song(SongFact {
                title: "Low Tide".into(),
                time: t,
                ..SongFact::default()
            })
            .unwrap(),
            game("7", "Echo Valley", "", None),
        ],
        song: t,
        ..CardsFile::default()
    };
    let at = |ms| f.at(ms).iter().map(|c| c.progress).collect::<Vec<_>>();
    assert_eq!(at(1_030_000), [0.5, -1.0]);
    assert_eq!(at(1_060_000), [0.75, -1.0]);
}

#[test]
fn the_cover_of_a_song_is_made_square_and_nothing_else_is_made_of_it() {
    let f = CardsFile {
        cards: vec![song(harbor_song(true)).unwrap()],
        ..CardsFile::default()
    };
    let of = |card, wide| {
        f.pictures(Sizes {
            card,
            wide,
            ..Sizes::default()
        })
    };
    let cover = PathBuf::from("/x/cover.jpg");
    assert_eq!(
        of(Some((432, 520)), Some((520, 292))),
        [(cover.clone(), Shape::Fill(432, 432))]
    );
    assert_eq!(of(None, None), [(cover, Shape::of(None))]);
}

#[test]
fn news_without_a_picture_have_the_games() {
    let fact = |k: &str, p: Option<&str>| NewsFact {
        key: k.into(),
        title: k.into(),
        picture: p.map(PathBuf::from),
        ..Default::default()
    };
    let files = |a: Option<&str>, b: Option<&str>| (a.map(PathBuf::from), b.map(PathBuf::from));
    let both = files(Some("/x/cover.jpg"), Some("/x/hero.jpg"));
    let of = |l: &[Card]| -> Vec<Files> {
        l.iter()
            .map(|c| (c.picture.clone(), c.wide.clone()))
            .collect()
    };
    // the wide one, then the cover: two cards side by side do not have the same picture
    let l = news("12", vec![fact("a", None), fact("b", None)], &both);
    let hero = Some("/x/hero.jpg");
    assert_eq!(
        of(&l),
        [files(hero, hero), files(Some("/x/cover.jpg"), hero)]
    );
    // one that has its own keeps it, and takes none of the others away
    let l = news(
        "12",
        vec![fact("a", Some("/n.jpg")), fact("b", None)],
        &both,
    );
    assert_eq!(of(&l), [files(Some("/n.jpg"), None), files(hero, hero)]);
    // a game with a cover only, and one with nothing
    let l = news(
        "12",
        vec![fact("a", None), fact("b", None)],
        &files(Some("/x/cover.jpg"), None),
    );
    assert_eq!(
        of(&l),
        [files(Some("/x/cover.jpg"), None), files(None, None)]
    );
    let l = news("12", vec![fact("a", None)], &(None, None));
    assert_eq!(of(&l), [files(None, None)]);
}

#[test]
fn the_row_has_one_order_and_names_a_game_once() {
    let told = [
        song(harbor_song(true)).unwrap(),
        game("7", "Echo Valley", "Last played yesterday", None),
        game("12", "Blue Harbor", "Last played today", None),
        news(
            "12",
            vec![NewsFact {
                key: "n".into(),
                title: "Patch 1.2".into(),
                ..Default::default()
            }],
            &(None, None),
        )
        .remove(0),
        downloads(
            &[Record {
                id: "a".into(),
                state: State::Active,
                ..Record::default()
            }],
            |_| (None, None),
        )
        .remove(0),
    ];
    let shot = Capture {
        path: "/x/a.png".into(),
        kind: Kind::Shot,
        game: String::new(),
        when: UNIX_EPOCH,
        len: None,
        size: 1,
    };
    let own = [
        capture(&shot, UNIX_EPOCH),
        playing(&facts("12", true), None, None),
    ];
    let kinds: Vec<String> = arrange(own, &told).into_iter().map(|c| c.kind).collect();
    assert_eq!(kinds, [PLAYING, MUSIC, DOWNLOAD, CAPTURES, NEWS, GAME]);
    // the same card twice is one card
    let twice = [told[0].clone(), told[0].clone()];
    assert_eq!(arrange([], &twice).len(), 1);
    // no game runs: every game may stand there
    assert_eq!(
        arrange([], &told).iter().filter(|c| c.kind == GAME).count(),
        2
    );
}

#[test]
fn the_file_comes_back_as_it_was_and_another_games_news_are_left_out() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("cards.json");
    let f = CardsFile {
        version: guide::FORMAT_VERSION,
        key: "12".into(),
        played_s: Some(3600),
        picture: Some("/x/12.jpg".into()),
        wide: Some("/x/12-wide.jpg".into()),
        song: SongTime {
            at_ms: 1,
            seen_ms: 2,
            length_ms: 3,
            playing: true,
        },
        cards: vec![
            news(
                "12",
                vec![NewsFact {
                    key: "n".into(),
                    title: "Patch".into(),
                    text: "What is new".into(),
                    picture: Some("/x/n.jpg".into()),
                    ..Default::default()
                }],
                &(None, None),
            )
            .remove(0),
            game("7", "Echo Valley", "", Some("/x/7.png".into())),
        ],
    };
    // what a guide needs of it: the wide one only of the cards that open, made of the other one when there is none
    let of = |card, wide| {
        let l = f.pictures(Sizes {
            card,
            wide,
            ..Sizes::default()
        });
        l.into_iter()
            .map(|(p, s)| (p.to_string_lossy().into_owned(), s))
            .collect::<Vec<_>>()
    };
    let (small, big) = (Shape::Fill(4, 5), Shape::Fill(8, 4));
    let want = [
        ("/x/12.jpg", small),
        ("/x/12-wide.jpg", big),
        ("/x/n.jpg", small),
        ("/x/n.jpg", big),
        ("/x/7.png", small),
    ];
    let want: Vec<_> = want.map(|(p, s)| (p.to_string(), s)).into();
    assert_eq!(of(Some((4, 5)), Some((8, 4))), want);
    // a theme that names no sizes gets small copies, and no wide ones
    let l = of(None, None);
    assert_eq!(l.len(), 3);
    assert!(l.iter().all(|w| w.1 == Shape::of(None)));
    f.write(&p).unwrap();
    assert_eq!(CardsFile::read(&p).unwrap(), f);
    assert_eq!(f.clone().of("12"), f);
    let other = f.of("13");
    assert_eq!(
        (other.played_s, other.picture, other.wide),
        (None, None, None)
    );
    assert_eq!(other.cards.len(), 1);
    // a card of a newer console with a word more, or one without all of them, is read
    std::fs::write(
        &p,
        r#"{"version":1,"cards":[{"id":"x","kind":"party","colour":"red"}]}"#,
    )
    .unwrap();
    let f = CardsFile::read(&p).unwrap();
    assert_eq!(
        (f.cards[0].kind.as_str(), f.cards[0].progress),
        ("party", -1.0)
    );
}

#[test]
fn the_foot_names_the_running_game_and_has_nothing_to_press() {
    let c = foot_playing(&facts("12", true), Some(72 * 60));
    assert_eq!(
        [&c.id, &c.head, &c.title, &c.line],
        [
            PLAYING,
            "Playing now",
            "Blue Harbor",
            "Playing for 1 h 12 min"
        ]
    );
    assert!(c.text.is_empty() && c.action.is_empty() && c.rows.is_empty());
}

#[test]
fn the_foot_names_the_game_played_last() {
    let line = |played: &str, s: i64| foot_last("7", "Echo Valley", played, s).line;
    assert_eq!(
        line("Played yesterday", 12 * 3600),
        "Yesterday, 12 h played"
    );
    assert_eq!(line("Played 3 days ago", 30), "3 days ago");
    assert_eq!(line("Played in June", 5400), "In June, 1.5 h played");
    assert_eq!(line("", 3600), "1 h played");
    let c = foot_last("7", "Echo Valley", "Played today", 0);
    assert_eq!(
        [&c.id, &c.head, &c.title, &c.key],
        [GAME, "Last played", "Echo Valley", "7"]
    );
    assert!(c.action.is_empty() && c.rows.is_empty());
}
