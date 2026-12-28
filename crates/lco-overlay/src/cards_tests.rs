use super::*;
use lco_core::guide_pictures::Sizes;

fn facts() -> RunningFacts {
    RunningFacts {
        uuid: "u".into(),
        id: "12".into(),
        name: "Blue Harbor".into(),
        can_stop: true,
    }
}
fn kinds(c: &Cards, now: Instant) -> Vec<String> {
    c.cards(None, now).into_iter().map(|c| c.kind).collect()
}
fn told(key: &str, cards: Vec<Card>) -> CardsFile {
    CardsFile {
        key: key.into(),
        played_s: Some(3600),
        cards,
        ..CardsFile::default()
    }
}
fn a_png(p: &Path) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    image::RgbImage::new(8, 4).save(p).unwrap();
}

#[test]
fn what_the_console_wrote_is_read_again_when_it_was_written_again() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("cards.json");
    let t = Instant::now();
    // no file: the game that runs is told all the same
    let mut c = Cards::new(
        Some(facts()),
        Some(Duration::from_secs(700)),
        None,
        file.clone(),
        Pictures::default(),
        t,
    );
    assert_eq!(kinds(&c, t), ["playing"]);
    assert_eq!(c.cards(None, t)[0].line, "Playing for 11 min");
    // it goes on by itself
    assert_eq!(
        c.cards(None, t + Duration::from_secs(60))[0].line,
        "Playing for 12 min"
    );
    told("12", vec![gc::game("7", "Echo Valley", "", None)])
        .write(&file)
        .unwrap();
    // not before a second is over: the loop comes back for it then
    c.tick(t + Duration::from_millis(500));
    assert_eq!(kinds(&c, t), ["playing"]);
    assert_eq!(c.wake(t), t + EVERY);
    c.tick(t + EVERY);
    assert_eq!(kinds(&c, t), ["playing", "game"]);
    assert_eq!(c.cards(None, t)[0].text, "1.2 h played in all");
    // a file that is broken for a moment changes nothing
    std::fs::write(&file, "{").unwrap();
    c.tick(t + EVERY * 2);
    assert_eq!(kinds(&c, t), ["playing", "game"]);
}

#[test]
fn a_console_that_is_gone_leaves_no_song_and_no_download() {
    let dir = tempfile::tempdir().unwrap();
    let (file, socket) = (dir.path().join("cards.json"), dir.path().join("sound.sock"));
    let t = Instant::now();
    let song = Card {
        id: gc::MUSIC.into(),
        kind: gc::MUSIC.into(),
        ..Card::default()
    };
    let download = Card {
        id: "download:7".into(),
        kind: gc::DOWNLOAD.into(),
        ..Card::default()
    };
    told(
        "12",
        vec![song, download, gc::game("7", "Echo Valley", "", None)],
    )
    .write(&file)
    .unwrap();
    let open = || {
        Cards::new(
            Some(facts()),
            None,
            None,
            file.clone(),
            Pictures::default(),
            t,
        )
        .heard_by(socket.clone())
    };
    // nobody listens: the games before it stay
    assert_eq!(kinds(&open(), t), ["playing", "game"]);
    let console = lco_core::guide_sound::bind(&socket).unwrap();
    assert_eq!(kinds(&open(), t), ["playing", "music", "download", "game"]);
    drop(console);
}

#[test]
fn after_a_press_the_console_is_heard_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("cards.json");
    let t = Instant::now();
    let song = |playing: bool| {
        let time = gc::SongTime {
            playing,
            at_ms: 60_000,
            length_ms: 120_000,
            seen_ms: gc::clock_ms() - 30_000,
        };
        let c = gc::song(gc::SongFact {
            player: "Spotify".into(),
            title: "Low Tide".into(),
            time,
            ..Default::default()
        });
        let f = CardsFile {
            song: time,
            ..told("12", c.into_iter().collect())
        };
        f.write(&file).unwrap();
        // (the clock of the files goes in steps)
        std::thread::sleep(Duration::from_millis(12));
    };
    song(true);
    let mut c = Cards::new(
        Some(facts()),
        None,
        None,
        file.clone(),
        Pictures::default(),
        t,
    );
    let row = |c: &Cards| c.cards(None, t)[1].rows[0].label.clone();
    // (half a minute after it was told of)
    let part = |c: &Cards| (c.cards(None, t)[1].progress * 100.0).round();
    assert_eq!(part(&c), 75.0);
    assert_eq!(
        (kinds(&c, t)[1].as_str(), row(&c)),
        ("music", "Pause".into())
    );
    // it was pressed: the loop comes back soon, and what the console wrote is on the card
    let ms = Duration::from_millis;
    c.pressed(t);
    assert_eq!(c.wake(t), t + SOON);
    song(false);
    c.stale = false;
    c.tick(t + ms(80));
    assert!(c.stale);
    assert_eq!((row(&c), part(&c)), ("Play".into(), 50.0));
    // and later it is looked at once a second again
    c.tick(t + ANSWER);
    assert!(c.answer.is_none());
    assert_eq!(c.wake(t), t + ANSWER + EVERY);
}

#[test]
fn the_newest_capture_is_found_beside_the_loop() {
    let dir = tempfile::tempdir().unwrap();
    let shelf = Shelf {
        pictures: dir.path().join("p"),
        videos: dir.path().join("v"),
        game: "Blue Harbor".into(),
        thumbs: dir.path().join("t"),
    };
    let t = Instant::now();
    let wait = |c: &mut Cards| {
        let end = Instant::now() + Duration::from_secs(20);
        while c.job.is_some() && Instant::now() < end {
            assert!(c.wake(t) <= t + SOON);
            c.tick(t);
            std::thread::sleep(Duration::from_millis(2));
        }
    };
    let mut c = Cards::new(
        Some(facts()),
        None,
        Some(shelf.clone()),
        dir.path().join("none.json"),
        Pictures::default(),
        t,
    );
    wait(&mut c);
    assert_eq!(kinds(&c, t), ["playing"], "no capture, no card");
    a_png(&shelf.pictures.join("Foyer/Blue Harbor/a.png"));
    c.refresh();
    wait(&mut c);
    let l = c.cards(None, t);
    assert_eq!(l[1].kind, "captures");
    assert_eq!(l[1].action, gc::OPEN_SHARE);
    assert!(l[1].picture.as_ref().is_some_and(|p| p.is_file()), "{l:?}");
}

type Size = Option<(u32, u32)>;
fn sized(a: &Two) -> (Size, Size) {
    let of = |i: &Option<Image>| i.as_ref().map(|i| (i.size().width, i.size().height));
    (of(&a.0), of(&a.1))
}

#[test]
fn a_picture_that_was_made_is_there_at_once_and_the_thread_makes_the_rest() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("a.png");
    a_png(&src);
    let pics = Pictures {
        sizes: Sizes {
            card: Some((40, 50)),
            wide: Some((60, 30)),
            ..Sizes::default()
        },
        store: Some(Store::new(dir.path().join("made"))),
    };
    let wait = |a: &mut Art| {
        let end = Instant::now() + Duration::from_secs(20);
        while !a.waiting.is_empty() && Instant::now() < end {
            a.tick();
            std::thread::sleep(Duration::from_millis(2));
        }
    };
    let opens = Card {
        picture: Some(src.clone()),
        text: "something to read".into(),
        ..Card::default()
    };
    // nothing is made yet: both come from the thread, exactly as large as they are drawn
    let mut a = Art::new(pics.clone());
    assert_eq!(sized(&a.of(&opens, true)), (None, None));
    assert_eq!(a.waiting.len(), 2);
    wait(&mut a);
    assert_eq!(sized(&a.of(&opens, true)), (Some((40, 50)), Some((60, 30))));
    // the next guide has the card's own in its first frame; the wide one waits for nobody
    let mut a = Art::new(pics.clone());
    assert_eq!(sized(&a.of(&opens, true)), (Some((40, 50)), None));
    wait(&mut a);
    assert_eq!(sized(&a.of(&opens, true)).1, Some((60, 30)));
    // beyond the edge of the screen neither is read in the loop
    let mut a = Art::new(pics.clone());
    assert_eq!(sized(&a.of(&opens, false)), (None, None));
    // a card that does not open has no wide one, but for the newest capture; and what cannot be made is asked for once
    let shut = Card {
        text: String::new(),
        ..opens.clone()
    };
    let capture = Card {
        kind: gc::CAPTURES.into(),
        ..shut.clone()
    };
    let mut a = Art::new(pics.clone());
    a.of(&capture, true);
    wait(&mut a);
    assert_eq!(sized(&a.of(&capture, true)).1, Some((60, 30)));
    let mut a = Art::new(pics);
    assert_eq!(sized(&a.of(&shut, true)), (Some((40, 50)), None));
    assert!(a.waiting.is_empty());
    std::fs::write(&src, "no picture").unwrap();
    assert_eq!(sized(&a.of(&opens, true)), (Some((40, 50)), None));
    wait(&mut a);
    assert_eq!(sized(&a.of(&opens, true)).1, None);
    assert!(a.waiting.is_empty());
}

#[test]
fn the_game_that_runs_has_the_consoles_picture_or_the_one_of_the_lists() {
    let dir = tempfile::tempdir().unwrap();
    let (big, small) = (dir.path().join("big.png"), dir.path().join("small.png"));
    a_png(&big);
    let t = Instant::now();
    let mut c = Cards::new(
        Some(facts()),
        None,
        None,
        dir.path().join("cards.json"),
        Pictures::default(),
        t,
    );
    assert_eq!(c.cards(Some(&small), t)[0].picture.as_ref(), Some(&small));
    c.told.picture = Some(big.clone());
    c.told.wide = Some(dir.path().join("gone.png"));
    let k = &c.cards(Some(&small), t)[0];
    assert_eq!((k.picture.as_ref(), k.wide.as_ref()), (Some(&big), None));
    // the icon of an app is not cut to a card
    c.told.picture = None;
    c.playing.as_mut().unwrap().id = "app:youtube".into();
    assert_eq!(c.cards(Some(&small), t)[0].picture, None);
}
