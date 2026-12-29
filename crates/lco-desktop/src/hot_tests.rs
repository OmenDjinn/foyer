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
            ..State::default()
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
            ..State::default()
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
        j(C::Overlay(Overlay::MangoHud, true)),
        j(C::Overlay(Overlay::MangoHud, false)),
        j(C::Overlay(Overlay::PresentMon, true)),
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
            C::Overlay(Overlay::MangoHud, false),
            C::Overlay(Overlay::PresentMon, true),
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
        ..State::default()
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

#[test]
fn the_fakes_game_has_an_overlay_once_it_is_switched() {
    let f = Fake::default();
    let now = |f: &Fake| {
        let s = read(f, Some(&[]));
        (s.mangohud, s.presentmon)
    };
    assert_eq!(now(&f), (Hud::Absent, Hud::Absent));
    apply(&f, Change::Overlay(Overlay::PresentMon, false), &[]).unwrap();
    assert_eq!(now(&f), (Hud::Absent, Hud::Shown(false)));
    apply(&f, Change::Overlay(Overlay::MangoHud, true), &[]).unwrap();
    assert_eq!(now(&f), (Hud::Shown(true), Hud::Shown(false)));
    // no game: nothing is asked
    assert_eq!(read(&f, None).mangohud, Hud::Absent);
}

#[test]
fn a_process_without_an_overlay_has_none() {
    // this test: neither MangoHud nor PresentMon is in it, and nothing is run or written to find that out
    let me = [std::process::id()];
    for o in [Overlay::MangoHud, Overlay::PresentMon] {
        assert_eq!(System.overlay(o, &me), Hud::Absent);
        assert!(System.show_overlay(o, &me, true).is_err());
    }
}

/// Slow, and says what it was told.
struct Slow(Mutex<Vec<u32>>);

impl Backend for Slow {
    fn volume(&self) -> Option<Level> {
        None
    }
    fn set_volume(&self, pct: u32, _: bool) -> Result<(), String> {
        std::thread::sleep(Duration::from_millis(60));
        self.0.lock().unwrap().push(pct);
        Ok(())
    }
    fn set_mute(&self, _: bool) -> Result<(), String> {
        Ok(())
    }
    fn brightness(&self) -> Option<u32> {
        None
    }
    fn set_brightness(&self, _: u32) -> Result<(), String> {
        Ok(())
    }
    fn game(&self, _: &[u32]) -> GameSound {
        GameSound::Silent
    }
    fn set_game(&self, _: &[u32], _: u32) -> Result<(), String> {
        Ok(())
    }
    fn overlay(&self, _: Overlay, _: &[u32]) -> Hud {
        Hud::Absent
    }
    fn show_overlay(&self, _: Overlay, _: &[u32], _: bool) -> Result<(), String> {
        Ok(())
    }
}

#[test]
fn whoever_ends_waits_for_the_last_step() {
    let b = Arc::new(Slow(Mutex::default()));
    let w = Worker::start(b.clone(), |_| ());
    for pct in [70, 75, 80] {
        w.send(Change::Volume { pct, wake: false }, vec![]);
    }
    w.finish(Duration::from_secs(10));
    assert_eq!(b.0.lock().unwrap().last(), Some(&80));
    // nothing waits: at once; and never longer than it is given
    let t = std::time::Instant::now();
    w.finish(Duration::from_secs(10));
    assert!(t.elapsed() < Duration::from_secs(5));
    w.send(
        Change::Volume {
            pct: 5,
            wake: false,
        },
        vec![],
    );
    w.finish(Duration::from_millis(5));
    assert!(t.elapsed() < Duration::from_secs(5));
}

/// Against a private sound server only (`PULSE_SERVER` and `PIPEWIRE_RUNTIME_DIR` point at it, the runtime directory is
/// its own): a native client that plays a tone stands still while its volume is changed step by step, as a game does
/// under the guide.
#[test]
#[ignore = "needs a private PipeWire: LCO_PRIVATE_AUDIO=1"]
fn the_volume_of_a_game_that_stands_still_is_kept_for_it() {
    use lco_core::game_halt::{Halter, Mode};
    assert_eq!(std::env::var("LCO_PRIVATE_AUDIO").as_deref(), Ok("1"));
    let ms = Duration::from_millis;
    let run = runtime_dir();
    std::fs::create_dir_all(&run).unwrap();
    for player in ["pw-play", "paplay"] {
        let mut c = Command::new(player)
            .arg(std::env::var("LCO_TONE").unwrap())
            .spawn()
            .unwrap();
        let pids = [c.id()];
        let real = || match game_streams(&pids)[..] {
            [s] => Some(s.pct),
            _ => None,
        };
        let until = |what: &dyn Fn() -> bool| {
            let t = std::time::Instant::now();
            while !what() {
                assert!(t.elapsed() < Duration::from_secs(5), "{player}");
                std::thread::sleep(ms(20));
            }
            t.elapsed()
        };
        until(&|| real().is_some());
        std::thread::sleep(ms(300));
        System.set_game(&pids, 70).unwrap();
        until(&|| real() == Some(70));
        let h = Halter::start(run.clone(), PROC.into(), std::process::id(), true).unwrap();
        for (last, steps) in [(100, vec![75, 80, 85, 90, 95, 100]), (40, vec![60, 40])] {
            h.halt(pids.to_vec(), Mode::Pause);
            until(&|| {
                std::fs::read_to_string(format!("/proc/{}/stat", pids[0]))
                    .unwrap()
                    .contains(") T ")
            });
            for pct in steps {
                let t = std::time::Instant::now();
                System.set_game(&pids, pct).unwrap();
                assert!(t.elapsed() < ms(500), "{player}: {:?}", t.elapsed());
                assert_eq!(System.game(&pids), GameSound::Level(pct), "{player}");
            }
            h.resume();
            let after = until(&|| real() == Some(last));
            eprintln!("{player}: {last} % {after:?} after the game was let go");
            assert_eq!(System.game(&pids), GameSound::Level(last));
            std::thread::sleep(ms(300));
            assert_eq!(real(), Some(last), "{player}: it stays");
        }
        // the console ends (or crashed) while it stands still
        h.halt(pids.to_vec(), Mode::Pause);
        std::thread::sleep(ms(200));
        System.set_game(&pids, 55).unwrap();
        lco_core::game_halt::recover(&run, Path::new(PROC), true);
        until(&|| real() == Some(55));
        h.quit(Duration::from_secs(2));
        let _ = c.kill();
        let _ = c.wait();
    }
}
