use super::*;
use std::process::Command;

fn intro(id: &str) -> Intro {
    Intro {
        id: id.into(),
        title: id.into(),
        secs: 1.0,
        video: PathBuf::new(),
        sound: None,
    }
}

#[test]
fn the_one_to_play() {
    let mine = [intro("x"), intro("y")];
    let at = |mode, chosen, seed| pick(&mine, mode, chosen, seed).map(|i| &*i.id);
    assert_eq!(at("one", "y", 0), Some("y"));
    assert_eq!(at("one", "gone", 0), Some("x"));
    assert_eq!(at("shuffle", "", 3), Some("y"));
    assert_eq!(at("off", "y", 3), None);
    assert_eq!(pick(&[], "shuffle", "", 3), None);
}

#[test]
fn a_name_that_can_be_shown() {
    assert_eq!(title_of("My_first intro.mp4"), "My first intro");
    assert_eq!(
        title_of("  A\u{202e}gnol \n\t title\u{0007} .webm"),
        "Agnol title"
    );
    assert_eq!(title_of("\u{200b}.mp4"), "\u{200b}.mp4");
}

fn has_ffmpeg() -> bool {
    Command::new("ffmpeg")
        .arg("-version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// A tiny film made here; `tone`: with sound.
fn film(to: &Path, secs: &str, tone: bool) {
    let mut c = Command::new("ffmpeg");
    c.args(["-v", "error", "-y", "-f", "lavfi", "-i"])
        .arg(format!("color=blue:s=64x36:d={secs}:r=5"));
    if tone {
        c.args(["-f", "lavfi", "-i"])
            .arg(format!("sine=f=440:d={secs}"))
            .arg("-shortest");
    }
    assert!(c.arg(to).status().is_ok_and(|s| s.success()), "{to:?}");
}

#[test]
fn what_lies_in_the_folder_is_an_intro_and_stays_as_it_is() {
    if !has_ffmpeg() {
        return;
    }
    let tmp = tempfile::tempdir().expect("a folder");
    let root = tmp.path().join("intros");
    assert!(!look(&root) && installed(&root).is_empty(), "no folder yet");
    std::fs::create_dir_all(&root).expect("it");
    film(&root.join("The_wave.mp4"), "0.6", true);
    film(&root.join("silent.MKV"), "0.6", false);
    film(&root.join("long.mp4"), "301", false);
    std::fs::write(root.join("broken.webm"), "no video").expect("it");
    std::fs::write(root.join("notes.txt"), "no video").expect("it");
    std::fs::write(root.join(".hidden.mp4"), "no video").expect("it");
    let before = std::fs::read(root.join("The_wave.mp4")).expect("it");
    // nobody has looked at them yet
    assert!(installed(&root).is_empty() && refused(&root).is_empty());
    assert!(look(&root));
    let l = installed(&root);
    let ids: Vec<&str> = l.iter().map(|i| &*i.id).collect();
    assert_eq!(ids, ["silent.MKV", "The_wave.mp4"]);
    assert_eq!(l[1].title, "The wave");
    assert!((0.3..1.0).contains(&l[1].secs), "{:?}", l[1]);
    assert!(l[1].sound.as_ref().is_some_and(|p| p.is_file()) && l[0].sound.is_none());
    let no = refused(&root);
    assert_eq!(no[0].0, "broken.webm");
    assert!(no[1].0 == "long.mp4" && no[1].1.contains("five minutes"));
    assert_eq!(no.len(), 2);
    // it was seen: nothing is made twice
    assert!(!look(&root));
    // the broken one was replaced by a good one (it had only been half copied), and another one was taken away
    film(&root.join("broken.webm"), "0.6", false);
    std::fs::remove_file(root.join("silent.MKV")).expect("it");
    assert!(look(&root));
    let ids: Vec<String> = installed(&root).into_iter().map(|i| i.id).collect();
    assert_eq!(ids, ["broken.webm", "The_wave.mp4"]);
    assert!(!root.join(".made/silent.MKV").exists());
    assert_eq!(
        std::fs::read(root.join("The_wave.mp4")).expect("it"),
        before
    );
}

/// Who downloaded intros with Foyer 0.3.0 or an older one still has them.
#[test]
fn the_downloaded_ones_stay() {
    let tmp = tempfile::tempdir().expect("a folder");
    let d = tmp.path().join("Epm87");
    std::fs::create_dir_all(&d).expect("it");
    std::fs::write(d.join("intro.webm"), "a video").expect("it");
    std::fs::write(d.join("sound.wav"), "a sound").expect("it");
    std::fs::write(
        d.join("intro.toml"),
        "id = \"Epm87\"\ntitle = \"Waves\"\nby = \"Ann\"\npage = \"\"\nsecs = 9.5\nsound = true\n",
    )
    .expect("it");
    std::fs::create_dir_all(tmp.path().join("n2MLP")).expect("it");
    std::fs::write(tmp.path().join("n2MLP/intro.webm"), "a video").expect("it");
    std::fs::create_dir_all(tmp.path().join("holiday films")).expect("it");
    std::fs::write(tmp.path().join("holiday films/intro.webm"), "a video").expect("it");
    assert!(!look(tmp.path()));
    let l = installed(tmp.path());
    assert_eq!(l.len(), 2, "{l:?}");
    assert_eq!(
        (&*l[1].id, &*l[1].title, l[1].secs),
        ("Epm87", "Waves", 9.5)
    );
    assert_eq!(l[1].sound, Some(d.join("sound.wav")));
    // nothing is written down about the other one
    assert_eq!((&*l[0].title, l[0].secs), ("n2MLP", LONGEST));
}
