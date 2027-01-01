//! The program `foyer-details` at work, and what happens when a version of it does not do its work.
use lco_details::{Ask, Host, No, PROGRAM, SHEET, Set, client, pages};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::{Mutex, mpsc};
use std::time::{Duration, Instant};

#[derive(Default)]
struct Stub {
    asked: Mutex<Vec<Ask>>,
    kept: Mutex<HashMap<String, Value>>,
    told: Mutex<Vec<Value>>,
    /// it stops when it is asked for the second time
    stops: bool,
}

impl Host for Stub {
    fn send(&self, a: &Ask) -> Result<String, No> {
        self.asked.lock().unwrap().push(a.clone());
        let u = &a.url;
        Ok(if u.contains("protondb") {
            json!({"tier": "gold", "total": 1200}).to_string()
        } else if u.contains("AreWeAntiCheatYet") {
            json!([{"status": "Supported", "storeIds": {"steam": "7"}, "anticheats": ["EAC"]}])
                .to_string()
        } else if u.contains("gamingbolt.com/tag/old-army/") {
            "<item><title>Old Army is back</title><link>https://gamingbolt.com/a</link>\
             <pubDate>Fri, 06 Nov 2026 15:44:35 +0000</pubDate></item>"
                .into()
        } else if u.contains("igdb.com") {
            assert_eq!(a.key, "igdb");
            json!([{"id": 2, "name": "Old Army", "summary": "Two men."}]).to_string()
        } else {
            return Err(No::Unavailable("answer 503".into()));
        })
    }
    fn kept(&self, name: &str) -> Option<(Value, bool)> {
        Some((self.kept.lock().unwrap().get(name)?.clone(), true))
    }
    fn keep(&self, name: &str, v: &Value, _: i64) {
        self.kept.lock().unwrap().insert(name.into(), v.clone());
    }
    fn tell(&self, v: Value) {
        self.told.lock().unwrap().push(v);
    }
    fn stopped(&self) -> bool {
        self.stops && !self.asked.lock().unwrap().is_empty()
    }
}

/// A version whose program is this file.
fn version(dir: &Path, program: &[u8]) -> Set {
    std::fs::create_dir_all(dir.join("bin")).unwrap();
    std::fs::write(dir.join(SHEET), include_str!("../details.json")).unwrap();
    let p = dir.join(PROGRAM);
    std::fs::write(&p, program).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    Set::read(dir).unwrap()
}

fn game(steam: Option<&str>) -> Value {
    json!(pages::Game {
        name: "Old Army".into(),
        slug: "old-army".into(),
        steam: steam.map(Into::into),
        ..Default::default()
    })
}

/// One after the other: what runs is one for the whole program.
#[test]
fn the_program_answers_and_what_is_built_in_does_when_it_cannot() {
    let (tx, heard) = mpsc::channel();
    let tx = Mutex::new(tx);
    client::listen(move |r| {
        let _ = tx.lock().unwrap().send(r);
    });
    let news = || heard.recv_timeout(Duration::from_secs(20)).expect("news");
    let t = tempfile::tempdir().unwrap();
    let real = std::fs::read(env!("CARGO_BIN_EXE_foyer-details")).unwrap();
    let (good, built_in) = (version(&t.path().join("1"), &real), Set::built_in());

    // every question gives the same through the program and inside
    let steam = game(Some("7"));
    let questions = [
        ("protondb", steam.clone()),
        ("anticheat", steam.clone()),
        ("igdb", game(None)),
        ("papers", json!("Old Army")),
        ("players", json!("7")),
        ("news", json!("7")),
        ("protondb", game(None)),
        ("nobody", game(None)),
    ];
    for (what, with) in &questions {
        let (a, b) = (Stub::default(), Stub::default());
        let of = |s: &Set, h: &Stub| client::ask::<Value>(s, h, what, with);
        let (x, y) = (of(&built_in, &a), of(&good, &b));
        assert_eq!(x, y, "{what}");
        assert_eq!(*a.asked.lock().unwrap(), *b.asked.lock().unwrap(), "{what}");
        assert_eq!(*a.told.lock().unwrap(), *b.told.lock().unwrap(), "{what}");
        assert_eq!(*a.kept.lock().unwrap(), *b.kept.lock().unwrap(), "{what}");
        if *what == "protondb" && *with == steam {
            let a: pages::Answer = serde_json::from_value(y.unwrap()).unwrap();
            assert_eq!(a.fields["protondb_tier"].value, json!("gold"));
        }
    }
    // it is said once that it works
    assert_eq!(news(), Ok(()));
    assert!(heard.try_recv().is_err());

    // who does not wait any more is not kept waiting
    let s = Stub {
        stops: true,
        ..Stub::default()
    };
    let r = client::ask::<Value>(&good, &s, "papers", &json!("Old Army"));
    assert_eq!(r, Err(No::Stopped));

    // programs that do not do their work: one each time a different way
    let hello = r#"echo '{"hello":{"interface":"1.0","version":"1"}}';"#;
    let bad = [
        ("exit 1".to_string(), "ended at once"),
        (
            "echo '{\"hello\":{\"interface\":\"9.0\"}}'; cat".into(),
            "interface 9.0",
        ),
        (format!("{hello} read a; exit 1"), "in the middle"),
        (
            format!("{hello} read a; echo '{{\"id\":1,\"done\":{{\"ok\":5}}}}'; cat"),
            "not understood",
        ),
        (
            format!("{hello} read a; echo '{{\"id\":1,\"ask\":5}}'; cat"),
            "a question that is none",
        ),
    ];
    for (n, (script, says)) in bad.iter().enumerate() {
        let dir = t.path().join(format!("bad{n}"));
        let set = version(&dir, format!("#!/bin/sh\n{script}\n").as_bytes());
        let ask = || client::ask::<pages::Answer>(&set, &Stub::default(), "protondb", &steam);
        let a = ask().expect("the built-in one answers");
        assert_eq!(a.fields["protondb_tier"].value, json!("gold"));
        let e = news().expect_err("a failure");
        assert!(e.contains(says), "{e}");
        // it is left alone for a while
        assert!(ask().is_ok() && heard.try_recv().is_err());
    }

    // one that went to sleep is started again, and nobody hears of it
    let sleepy = format!(
        "#!/bin/sh\nFOYER_DETAILS_IDLE_MS=100 exec {}\n",
        env!("CARGO_BIN_EXE_foyer-details")
    );
    let set = version(&t.path().join("sleepy"), sleepy.as_bytes());
    for _ in 0..3 {
        let r = client::ask::<pages::Answer>(&set, &Stub::default(), "protondb", &steam);
        assert!(r.is_ok());
        std::thread::sleep(Duration::from_millis(400));
    }
    let l: Vec<_> = heard.try_iter().collect();
    assert!(!l.is_empty() && l.iter().all(Result::is_ok), "{l:?}");
    several_questions_at_once();
}

fn several_questions_at_once() {
    let t = tempfile::tempdir().unwrap();
    let real = std::fs::read(env!("CARGO_BIN_EXE_foyer-details")).unwrap();
    let set = version(t.path(), &real);
    let from = Instant::now();
    std::thread::scope(|s| {
        for n in 0..8 {
            let set = &set;
            s.spawn(move || {
                for _ in 0..20 {
                    let what = ["protondb", "anticheat"][n % 2];
                    let r =
                        client::ask::<pages::Answer>(set, &Stub::default(), what, &game(Some("7")));
                    assert_eq!(r.unwrap().fields.len(), 1);
                }
            });
        }
    });
    println!("160 questions: {:?}", from.elapsed());
}
