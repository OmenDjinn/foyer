use super::*;
use crate::index::{HOME, IMAGE};
use crate::place::PROGRAM;
use crate::testing::{Pc, appimage, files, put, v};

#[test]
fn a_version_is_made_ready() {
    let pc = Pc::with(&files("0.1.0", &[]));
    let from = Source::Folder(pc.release("0.2.0", &files("0.2.0", &[])));
    let net = Net::quick();
    let index = net.index(&from).unwrap();
    std::fs::create_dir_all(pc.p.updates()).unwrap();
    let old = pc.p.updates().join("other.part");
    std::fs::write(&old, "x").unwrap();
    let mut steps = vec![];
    let stop = AtomicBool::new(false);
    let set = get(&net, &from, &index, &pc.p, &stop, &mut |s| steps.push(s)).unwrap();
    assert_eq!((set.version.to_string().as_str(), set.db), ("0.2.0", 5));
    assert_eq!(steps.first(), Some(&Step::Fetching(0)));
    let size = index.files[HOME].size;
    assert_eq!(
        steps[steps.len() - 2..],
        [Step::Fetching(size), Step::Checking]
    );
    assert!(!old.exists(), "an older download is not kept");
    let left: Vec<_> = std::fs::read_dir(pc.p.updates())
        .unwrap()
        .flatten()
        .map(|e| e.file_name())
        .collect();
    assert_eq!(left, ["sets"]);
}

#[test]
fn a_version_that_does_not_run_here_or_does_not_fit_on_the_disk() {
    let pc = Pc::with(&files("0.1.0", &[]));
    let net = Net::quick();
    let stop = AtomicBool::new(false);
    let mut broken = files("0.2.0", &[]);
    broken.insert("bin/lutris-console".into(), "#!/bin/sh\nexit 127\n".into());
    let from = Source::Folder(pc.release("0.2.0", &broken));
    let mut index = net.index(&from).unwrap();
    let r = get(&net, &from, &index, &pc.p, &stop, &mut |_| ());
    assert!(matches!(r, Err(Trouble::Unfit(_))), "{r:?}");
    index.files.get_mut(HOME).unwrap().unpacked = 1 << 60;
    let r = get(&net, &from, &index, &pc.p, &stop, &mut |_| ());
    assert!(matches!(r, Err(Trouble::Room(n)) if n > 1 << 60), "{r:?}");
}

#[test]
fn a_program_has_to_answer_as_foyer_does() {
    let pc = Pc::new();
    let at = pc.dir.path().join("p");
    let helper = pc.p.data.join("lutris-console/helper/lco_lutris_helper.py");
    let run = |text: &str| {
        put(&at, &format!("#!/bin/sh\n{text}\n"), "bin/x");
        probe(&at, &v("0.2.0"), &pc.p)
    };
    let good = format!(
        "[ $1 = --version ] && echo lutris-console 0.2.0 || echo {}",
        helper.display()
    );
    assert_eq!(run(&good), Ok(()));
    for bad in [
        "echo lutris-console 0.2.0",
        "echo lutris-console 0.2.0+e2e",
        "echo lutris-console 0.1.0",
        "exit 0",
        "exit 1",
        &format!("{good}; exit 3"),
    ] {
        assert!(run(bad).is_err(), "{bad}");
    }
    // our test variables do not reach it: they would make another program of it
    // SAFETY: no other test reads this name
    unsafe { std::env::set_var("LCO_UPDATE_TEST_PROBE", "1") };
    assert_eq!(
        run(&format!(
            "[ -z \"$LCO_UPDATE_TEST_PROBE\" ] || exit 1; {good}"
        )),
        Ok(())
    );
    assert!(probe(&pc.dir.path().join("none"), &v("0.2.0"), &pc.p).is_err());
}

/// The recorder needs the FFmpeg it was built with. Where that is another one the update comes without it, and the
/// recorder that is installed goes on working.
#[test]
fn a_helper_that_does_not_start_here_does_not_replace_one_that_does() {
    const REC: &str = "lib/lutris-console/gsr/gpu-screen-recorder";
    const ARIA: &str = "lib/lutris-console/aria2c/aria2c";
    let good = "#!/bin/sh\n[ $1 = --version ]\n";
    let pc = Pc::with(&files("0.1.0", &[(REC, good)]));
    let new = files(
        "0.2.0",
        &[(REC, "#!/bin/sh\nexit 127\n"), (ARIA, "no program")],
    );
    let set = pc.ready("0.2.0", &new);
    let set = crate::set::Set::open(&pc.p.sets(), &set.id).unwrap();
    assert_eq!(set.check(), Ok(()));
    assert_eq!(set.list.files.len(), new.len() - 2);
    assert_eq!(pc.starts(), 2);
    assert_eq!(pc.version(), "0.2.0");
    let mut want = new;
    want.remove(ARIA);
    want.insert(REC.into(), good.into());
    assert_eq!(pc.installed(), want);
    assert!(pc.manifest_is(&want), "it is still listed");
}

#[test]
fn an_appimage_is_taken_as_it_is() {
    let (net, stop) = (Net::quick(), AtomicBool::new(false));
    let pc = Pc::of_an_image().having(&appimage("0.1.0", 1));
    let new = appimage("0.2.0", 2);
    let from = Source::Folder(pc.release("0.2.0", &new));
    let mut index = net.index(&from).unwrap();
    let named = get(&net, &from, &index, &pc.p, &stop, &mut |_| ()).unwrap();
    assert_eq!((named.version, named.db), (v("0.2.0"), 5));
    let set = crate::set::Set::open(&pc.p.sets(), &named.id).unwrap();
    assert_eq!(set.check(), Ok(()));
    assert_eq!(set.list.files.keys().collect::<Vec<_>>(), [PROGRAM]);
    assert_eq!(
        (set.list.notes.as_str(), set.list.by_hand),
        ("New in 0.2.0", false)
    );
    let text = std::fs::read_to_string(set.program()).unwrap();
    assert_eq!(text, new[PROGRAM]);
    // the release has none for it
    let was = index.files.remove(IMAGE).unwrap();
    let r = get(&net, &from, &index, &pc.p, &stop, &mut |_| ());
    assert!(matches!(r, Err(Trouble::Gone)), "{r:?}");
    // another file than the index says
    let other = crate::index::Package {
        sha256: "a".repeat(64),
        ..was
    };
    index.files.insert(IMAGE.into(), other);
    let r = get(&net, &from, &index, &pc.p, &stop, &mut |_| ());
    assert!(matches!(r, Err(Trouble::Broken(_))), "{r:?}");
    // it does not start here
    for text in [
        "#!/bin/sh\nexit 127\n",
        "no program",
        "#!/bin/sh\necho lutris-console 0.1.0\n",
    ] {
        let bad = crate::testing::Files::from([(PROGRAM.into(), text.into())]);
        let from = Source::Folder(pc.release("0.2.0", &bad));
        let index = net.index(&from).unwrap();
        let r = get(&net, &from, &index, &pc.p, &stop, &mut |_| ());
        assert!(matches!(r, Err(Trouble::Unfit(_))), "{r:?}");
    }
    assert_eq!(pc.version(), "0.1.0");
}

/// It has its files with it, and one that has to unpack itself is told so.
#[test]
fn an_appimage_is_asked_the_way_it_will_be_started() {
    let mut pc = Pc::of_an_image();
    let at = pc.dir.path().join("p");
    let run = |pc: &Pc, text: &str| {
        put(&at, &format!("#!/bin/sh\n{text}\n"), "bin/x");
        probe(&at, &v("0.2.0"), &pc.p)
    };
    let says = |first: &str| format!("[ $1 = {first} ] && echo lutris-console 0.2.0");
    assert_eq!(run(&pc, &says("--version")), Ok(()));
    assert!(run(&pc, "echo lutris-console 0.2.1").is_err());
    pc.p.image.as_mut().unwrap().unpacked = true;
    assert!(run(&pc, &says("--version")).is_err());
    let all = "[ \"$*\" = '--appimage-extract-and-run --version' ] && echo lutris-console 0.2.0";
    assert_eq!(run(&pc, all), Ok(()));
}
