//! What InputPlumber hears about the games, with a stand-in for it on a private bus.
//!
//! The one test sets the address of the system bus for its whole process, before the first call.

use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use lco_desktop::playing::{Playing, tell, when_settled};
use tokio::runtime::Runtime;
use zbus::fdo::ObjectManager;
use zbus::{Connection, interface};

mod common;
use common::start_bus;

const NAME: &str = "org.shadowblip.InputPlumber";
const ROOT: &str = "/org/shadowblip/InputPlumber";
const PATH: &str = "/org/shadowblip/InputPlumber/Manager";

type Heard = Arc<Mutex<Vec<String>>>;

/// Ours, or an older one of ours by its features
struct InputPlumber {
    features: Vec<&'static str>,
    /// How long it takes to give everybody the right controller
    needs: Duration,
    heard: Heard,
}

#[interface(name = "org.shadowblip.InputManager")]
impl InputPlumber {
    #[zbus(property)]
    fn lco_features(&self) -> Vec<&str> {
        self.features.clone()
    }

    #[zbus(property)]
    fn game_running(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn set_game_running(&mut self, is_running: bool) {
        let mut heard = self.heard.lock().unwrap();
        heard.push(format!("running: {is_running}"));
    }

    async fn set_game(&self, is_running: bool, gamepad_type: &str, processes: Vec<u32>) -> bool {
        tokio::time::sleep(self.needs).await;
        let mut heard = self.heard.lock().unwrap();
        heard.push(format!("{is_running} {gamepad_type:?} {processes:?}"));
        true
    }
}

struct Stock(Heard);

#[interface(name = "org.shadowblip.InputManager")]
impl Stock {
    #[zbus(property)]
    fn manage_all_devices(&self) -> bool {
        self.0.lock().unwrap().push("asked".to_owned());
        true
    }
}

struct Bench {
    rt: Runtime,
    heard: Heard,
}

impl Bench {
    fn connect(&self) -> Connection {
        self.rt.block_on(Connection::system()).unwrap()
    }

    /// InputPlumber answers from then on, but only listens a while later.
    fn own_name(&self, c: &Connection) {
        self.rt.block_on(async {
            let objects = c.object_server();
            objects.at(ROOT, ObjectManager).await.unwrap();
            c.request_name(NAME).await.unwrap();
        });
    }

    fn serve(&self, c: &Connection, features: &[&'static str], needs: Duration) {
        let stand_in = InputPlumber {
            features: features.to_vec(),
            needs,
            heard: self.heard.clone(),
        };
        self.serve_any(c, stand_in);
    }

    fn serve_any(&self, c: &Connection, stand_in: impl zbus::object_server::Interface) {
        let served = self
            .rt
            .block_on(async { c.object_server().at(PATH, stand_in).await });
        assert!(served.unwrap());
    }

    fn start(&self, features: &[&'static str], needs: Duration) -> Connection {
        let c = self.connect();
        self.serve(&c, features, needs);
        self.own_name(&c);
        c
    }

    fn stop(&self, c: Connection) {
        self.rt.block_on(c.close()).unwrap();
    }

    /// Everything heard since the last call, once there is something
    fn next(&self) -> Vec<String> {
        let start = Instant::now();
        loop {
            let heard = std::mem::take(&mut *self.heard.lock().unwrap());
            if !heard.is_empty() {
                return heard;
            }
            assert!(start.elapsed() < Duration::from_secs(5), "it heard nothing");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn assert_silence(&self) {
        std::thread::sleep(Duration::from_millis(400));
        assert!(self.heard.lock().unwrap().is_empty());
    }
}

fn game(is_xbox_only: bool, processes: &[u32]) -> Playing {
    Playing {
        is_on: true,
        is_xbox_only,
        processes: processes.to_vec(),
    }
}

/// How long the start of a game waits now
fn wait() -> Duration {
    let start = Instant::now();
    let (tx, rx) = mpsc::channel();
    when_settled(move || tx.send(()).unwrap());
    rx.recv_timeout(Duration::from_secs(20)).unwrap();
    start.elapsed()
}

#[test]
fn inputplumber_always_hears_the_newest() {
    let dir = tempfile::tempdir().unwrap();
    let (_daemon, address) = start_bus(dir.path(), false).expect("a private bus");
    unsafe {
        std::env::set_var("DBUS_SYSTEM_BUS_ADDRESS", &address);
        std::env::remove_var(lco_desktop::ENV_TEST_MODE);
        std::env::remove_var(lco_desktop::ENV_SANDBOX_MARKER);
    }
    let bench = Bench {
        rt: Runtime::new().unwrap(),
        heard: Heard::default(),
    };
    let ours = ["waiting-players", "game-type"];
    let quick = Duration::ZERO;

    // Nobody waits for one that is not there.
    tell(game(true, &[]));
    assert!(wait() < Duration::from_secs(1));

    // It is told as soon as it starts, and the same thing only once.
    let inputplumber = bench.start(&ours, quick);
    assert_eq!(bench.next(), [r#"true "xb360" []"#]);
    tell(game(true, &[]));
    bench.assert_silence();
    tell(game(true, &[7, 8]));
    assert_eq!(bench.next(), [r#"true "xb360" [7, 8]"#]);
    tell(game(false, &[7]));
    assert_eq!(bench.next(), [r#"true "" [7]"#]);

    // Another one does not know of the game. This one can only be spoken to a while after it has its name.
    bench.stop(inputplumber);
    let inputplumber = bench.connect();
    bench.own_name(&inputplumber);
    std::thread::sleep(Duration::from_millis(600));
    bench.serve(&inputplumber, &ours, quick);
    assert_eq!(bench.next(), [r#"true "" [7]"#]);
    tell(Playing::default());
    assert_eq!(bench.next(), [r#"false "" []"#]);
    bench.stop(inputplumber);

    // Without a game, there is nothing to say.
    let slow = Duration::from_millis(700);
    let inputplumber = bench.start(&ours, slow);
    bench.assert_silence();

    // A game starts when everybody has the right controller.
    tell(game(true, &[]));
    assert!(wait() >= slow - Duration::from_millis(50));
    assert_eq!(bench.next(), [r#"true "xb360" []"#]);
    assert!(wait() < Duration::from_millis(200));
    // What is said in the meantime counts too.
    tell(game(false, &[]));
    std::thread::sleep(Duration::from_millis(50));
    tell(game(true, &[9]));
    assert!(wait() >= slow);
    assert_eq!(bench.next(), [r#"true "" []"#, r#"true "xb360" [9]"#]);
    // A start that was given up, and the same one again: the controllers are on their way back by now.
    tell(Playing::default());
    std::thread::sleep(Duration::from_millis(50));
    tell(game(true, &[9]));
    assert!(wait() >= slow);
    assert_eq!(bench.next(), [r#"false "" []"#, r#"true "xb360" [9]"#]);
    bench.stop(inputplumber);

    // An older one only wants to know whether there is a game.
    let inputplumber = bench.start(&ours[..1], quick);
    assert_eq!(bench.next(), ["running: true"]);
    tell(Playing::default());
    assert_eq!(bench.next(), ["running: false"]);
    bench.stop(inputplumber);

    // The stock one does not want to know anything, and nobody waits for it.
    let c = bench.connect();
    bench.serve_any(&c, Stock(bench.heard.clone()));
    bench.own_name(&c);
    tell(game(true, &[]));
    assert!(wait() < Duration::from_secs(1));
}
