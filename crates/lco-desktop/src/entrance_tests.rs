use super::*;
use std::os::unix::fs::PermissionsExt;
use std::sync::mpsc;
use std::time::Instant;

fn scene(d: &Path) -> Scene {
    Scene {
        output: "DP-2".into(),
        color: [4, 7, 10],
        signs: vec![
            Sign {
                file: Some(d.join("there is none.png")),
                size: 600.0,
                breathes: 0.0,
                to: None,
            },
            Sign {
                file: None,
                size: 200.0,
                breathes: 7.0,
                to: Some(Place {
                    left: None,
                    right: Some(184.0),
                    down: 411.0,
                    size: 96.0,
                }),
            },
        ],
        comes: 400,
        goes: 650,
        still: false,
    }
}

#[test]
fn a_scene_arrives_whole_and_a_picture_that_is_not_there_is_left_out() {
    let d = tempfile::tempdir().unwrap();
    let s = scene(d.path());
    let line = serde_json::to_string(&s).unwrap();
    assert!(!line.contains('\n'), "it is one line");
    let back: Scene = serde_json::from_str(&line).unwrap();
    assert_eq!(back, s);
    let c = s.cloth();
    assert_eq!((c.color, c.pictures.len(), c.limit), ([4, 7, 10], 1, LIMIT));
    assert!(c.mouse && !c.still);
    let p = &c.pictures[0];
    assert_eq!((p.size, p.breathes, p.to), (200.0, 1.0, s.signs[1].to));
}

/// A program that takes the part of the second process and writes down what it is told.
fn stand_in(d: &Path, name: &str, answers: &str) -> std::path::PathBuf {
    let (f, out) = (d.join(name), d.join(format!("{name}.said")));
    let text = format!(
        "#!/bin/sh\nread scene\n{answers}\nread word\necho \"$1 $word $scene\" > '{0}.part'\nmv '{0}.part' '{0}'\n",
        out.display()
    );
    std::fs::write(&f, text).unwrap();
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
    f
}

fn said(d: &Path, name: &str) -> String {
    let f = d.join(format!("{name}.said"));
    let until = Instant::now() + Duration::from_secs(20);
    while !f.exists() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
    }
    std::fs::read_to_string(f).unwrap_or_default()
}

/// Start it, and wait until it says whether the screen is covered. (A test that runs beside this one may be starting a program
/// just now, which holds the file open for a moment: "text file busy".)
fn cover(program: &Path, s: &Scene) -> std::io::Result<bool> {
    loop {
        let (tx, rx) = mpsc::channel();
        let r = begin(program, s, move |c| {
            let _ = tx.send(c);
        });
        match r {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(e) => return Err(e),
            Ok(()) => return Ok(rx.recv_timeout(Duration::from_secs(20)).unwrap()),
        }
    }
}

/// One test: there is one entrance in a program.
#[test]
fn it_is_held_goes_when_it_is_told_and_is_handed_on() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let s = scene(d);
    let word = |name: &str| {
        said(d, name)
            .split(' ')
            .take(2)
            .collect::<Vec<_>>()
            .join(" ")
    };
    assert!(!is_held());
    lift();

    // it covers, and goes when it is told
    let a = stand_in(d, "a", "echo covered");
    assert!(cover(&a, &s).unwrap());
    assert!(is_held());
    lift();
    assert!(!is_held());
    assert_eq!(word("a"), "--entrance go");
    let line = said(d, "a");
    let scene_said = line.trim().splitn(3, ' ').nth(2).unwrap();
    assert_eq!(serde_json::from_str::<Scene>(scene_said).unwrap(), s);

    // a desktop that cannot
    let b = stand_in(d, "b", "exit 1");
    assert!(!cover(&b, &s).unwrap());
    lift();
    // no such program
    assert!(cover(&d.join("none"), &s).is_err());
    assert!(!is_held());

    // another look is chosen meanwhile: the first one goes
    let (c, e) = (
        stand_in(d, "c", "echo covered"),
        stand_in(d, "e", "echo covered"),
    );
    assert!(cover(&c, &s).unwrap());
    assert!(cover(&e, &s).unwrap());
    assert_eq!(word("c"), "--entrance go");
    assert!(is_held() && !d.join("e.said").exists());

    // the program that takes the place of this one gets it, any other does not
    let sh = |text: &str| {
        let mut c = Command::new("sh");
        c.args(["-c", text]).stderr(Stdio::null());
        c
    };
    let pipe = held().as_ref().unwrap().pipe.as_raw_fd();
    let there = format!("[ -e /proc/self/fd/{pipe} ]");
    assert!(!sh(&there).status().unwrap().success());
    let mut next = sh(&format!(
        "{there} && [ \"${{LCO_ENTRANCE%%:*}}\" = {pipe} ] && echo \"${{LCO_ENTRANCE#*:}}\""
    ));
    hand_on(&mut next);
    let out = next.output().unwrap();
    let process = held().as_ref().unwrap().process;
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        process.to_string()
    );
    hold_again();
    assert!(!sh(&there).status().unwrap().success());

    // that program takes it: it is the one of before
    let h = held().take().unwrap();
    let file = std::os::fd::IntoRawFd::into_raw_fd(h.pipe);
    let set = |v: &str| {
        // SAFETY: no other test reads this name
        unsafe { std::env::set_var(ENV, v) }
    };
    for wrong in ["", "7", "x:y", "1:1", "99999:1", ":"] {
        set(wrong);
        take();
        assert!(!is_held(), "{wrong:?}");
        assert!(std::env::var_os(ENV).is_none(), "nothing else gets it");
    }
    set(&format!("{file}:{}", h.process));
    take();
    assert!(is_held() && std::env::var_os(ENV).is_none());
    assert!(!sh(&there).status().unwrap().success(), "only for this one");
    assert!(!d.join("e.said").exists(), "it hangs all the while");
    lift();
    assert_eq!(word("e"), "--entrance go");

    // the end of the program is a word too
    let f = stand_in(d, "f", "echo covered");
    assert!(cover(&f, &s).unwrap());
    drop(held().take());
    assert!(said(d, "f").starts_with("--entrance  {"));
    // nothing to hand on: the next program is told nothing
    let mut c = sh("[ -z \"$LCO_ENTRANCE\" ]");
    hand_on(&mut c);
    assert!(c.status().unwrap().success());
}
