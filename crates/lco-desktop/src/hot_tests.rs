use super::*;
use lco_core::hot::{BRIGHTNESS, GAME_VOLUME, VOLUME, nudge, press};

#[test]
fn the_fake_keeps_what_it_is_told() {
    let f = Fake::default();
    let s = read(&f, None);
    assert_eq!(
        s,
        State {
            volume: Some(Level {
                pct: 65,
                muted: false
            }),
            brightness: Some(80),
            game: GameSound::NoGame,
        }
    );
    // a game runs: its sound is there
    assert_eq!(read(&f, Some(&[1])).game, GameSound::Level(100));
    let (_, c) = nudge(&s, VOLUME, 1).unwrap();
    apply(&f, c, &[]).unwrap();
    let (_, c) = nudge(&s, BRIGHTNESS, -1).unwrap();
    apply(&f, c, &[]).unwrap();
    let with_game = read(&f, Some(&[1]));
    let (_, c) = nudge(&with_game, GAME_VOLUME, -1).unwrap();
    apply(&f, c, &[1]).unwrap();
    assert_eq!(
        read(&f, Some(&[1])),
        State {
            volume: Some(Level {
                pct: 70,
                muted: false
            }),
            brightness: Some(75),
            game: GameSound::Level(95),
        }
    );
}

#[test]
fn the_fake_mutes_and_a_step_up_wakes_it() {
    let f = Fake::default();
    let s = read(&f, None);
    let (muted, c) = press(&s, VOLUME).unwrap();
    apply(&f, c, &[]).unwrap();
    assert_eq!(read(&f, None), muted);
    assert_eq!(
        read(&f, None).volume,
        Some(Level {
            pct: 65,
            muted: true
        })
    );
    // down keeps the mute, up takes it off
    let (_, c) = nudge(&muted, VOLUME, -1).unwrap();
    apply(&f, c, &[]).unwrap();
    assert_eq!(
        read(&f, None).volume,
        Some(Level {
            pct: 60,
            muted: true
        })
    );
    let (_, c) = nudge(&read(&f, None), VOLUME, 1).unwrap();
    apply(&f, c, &[]).unwrap();
    assert_eq!(
        read(&f, None).volume,
        Some(Level {
            pct: 65,
            muted: false
        })
    );
}

#[test]
fn a_test_world_gets_the_fake() {
    // the tests of this crate run with the sandbox marker or in test mode only when the harness sets them: the choice
    // itself is `fakes_required`, and the fake never runs a program
    let b: Arc<dyn Backend> = Arc::new(Fake::default());
    assert_eq!(b.brightness(), Some(80));
    assert!(b.set_brightness(250).is_ok());
    assert_eq!(b.brightness(), Some(100));
}

#[test]
fn a_game_without_processes_has_no_streams() {
    // no program is run for an empty list
    assert!(game_streams(&[]).is_empty());
    assert!(game_pids(&[]).is_empty());
    assert!(game_pids(&[0, -4]).is_empty());
}

#[test]
fn waiting_changes_of_one_setting_become_the_last_one() {
    use lco_core::hot::Change as C;
    let j = |c: C| (c, Vec::<i32>::new());
    let out = coalesce(vec![
        j(C::Volume {
            pct: 60,
            wake: true,
        }),
        j(C::Volume {
            pct: 65,
            wake: false,
        }),
        j(C::Volume {
            pct: 70,
            wake: false,
        }),
        j(C::Mute(true)),
        j(C::Volume {
            pct: 75,
            wake: false,
        }),
        j(C::Brightness(40)),
        j(C::Brightness(45)),
        j(C::Game(10)),
        j(C::Game(15)),
        j(C::Mute(false)),
        j(C::Mute(true)),
    ]);
    let changes: Vec<C> = out.iter().map(|x| x.0).collect();
    assert_eq!(
        changes,
        [
            C::Volume {
                pct: 70,
                wake: true
            },
            C::Mute(true),
            C::Volume {
                pct: 75,
                wake: false
            },
            C::Brightness(45),
            C::Game(15),
            C::Mute(false),
            C::Mute(true),
        ]
    );
    assert!(coalesce(Vec::new()).is_empty());
}

#[test]
fn the_worker_makes_the_changes_in_order() {
    let f = Arc::new(Fake::default());
    assert!(f.instant());
    let w = Worker::start(f.clone(), |e| panic!("{e}"));
    w.send(
        Change::Volume {
            pct: 20,
            wake: false,
        },
        vec![],
    );
    w.send(Change::Brightness(30), vec![]);
    w.send(Change::Mute(true), vec![]);
    w.send(Change::Game(55), vec![]);
    let want = State {
        volume: Some(Level {
            pct: 20,
            muted: true,
        }),
        brightness: Some(30),
        game: GameSound::Level(55),
    };
    let until = std::time::Instant::now() + Duration::from_secs(5);
    while read(&*f, Some(&[])) != want && std::time::Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(read(&*f, Some(&[])), want);
    // a game known by its windows: no window, no process, and the fake has its sound all the same
    assert_eq!(read_roots(&*f, Some(&[])).game, GameSound::Level(55));
    assert_eq!(read_roots(&*f, None).game, GameSound::NoGame);
}
