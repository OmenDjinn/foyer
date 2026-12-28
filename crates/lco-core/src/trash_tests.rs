use super::*;

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("lco-core-trash-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn any_regular_file_is_moved_never_deleted() {
    let d = tmp("move");
    let t = d.join("Trash");
    let dir = d.join("Videos/Foyer/Game");
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("Game 2026-12-22 23-57-00.mp4");
    std::fs::write(&f, "one").unwrap();
    trash_in(&t, &f).unwrap();
    assert!(!f.exists());
    assert_eq!(
        std::fs::read_to_string(t.join("files/Game 2026-12-22 23-57-00.mp4")).unwrap(),
        "one"
    );
    let info =
        std::fs::read_to_string(t.join("info/Game 2026-12-22 23-57-00.mp4.trashinfo")).unwrap();
    assert!(info.starts_with("[Trash Info]\nPath="), "{info}");
    assert!(info.contains("Game%202026-12-22%2023-57-00.mp4"), "{info}");
    assert!(info.contains("DeletionDate="));
    // the same name again: a new name, nothing overwritten
    std::fs::write(&f, "two").unwrap();
    trash_in(&t, &f).unwrap();
    assert_eq!(
        std::fs::read_to_string(t.join("files/Game 2026-12-22 23-57-00.mp4")).unwrap(),
        "one"
    );
    assert_eq!(
        std::fs::read_to_string(t.join("files/Game 2026-12-22 23-57-00.1.mp4")).unwrap(),
        "two"
    );
    assert!(
        t.join("info/Game 2026-12-22 23-57-00.1.mp4.trashinfo")
            .is_file()
    );
    // a .png and a file with no extension go the same way
    let p = dir.join("shot.png");
    std::fs::write(&p, "x").unwrap();
    trash_in(&t, &p).unwrap();
    let n = dir.join("noext");
    std::fs::write(&n, "x").unwrap();
    trash_in(&t, &n).unwrap();
    assert!(t.join("files/shot.png").is_file() && t.join("files/noext").is_file());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn folders_links_and_missing_paths_are_refused() {
    let d = tmp("refuse");
    let t = d.join("Trash");
    let dir = d.join("caps");
    std::fs::create_dir_all(&dir).unwrap();
    assert!(trash_in(&t, &dir).is_err());
    assert!(trash_in(&t, &dir.join("missing.mp4")).is_err());
    let real = dir.join("real.png");
    std::fs::write(&real, "x").unwrap();
    let link = dir.join("link.png");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    assert!(trash_in(&t, &link).is_err());
    assert!(link.exists() && real.exists());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn percent_encoding_and_dates() {
    assert_eq!(
        percent_encode_path("/a b/Caf\u{e9}.mp4"),
        "/a%20b/Caf%C3%A9.mp4"
    );
    let s = deletion_date(UNIX_EPOCH + std::time::Duration::from_secs(86_400 * 400));
    assert_eq!(s.len(), 19);
    assert_eq!(&s[10..11], "T");
}

#[test]
fn a_name_that_is_not_utf8_keeps_its_bytes_in_the_restore_path() {
    use std::os::unix::ffi::OsStrExt;
    let d = tmp("bytes");
    let t = d.join("Trash");
    let dir = d.join(std::ffi::OsStr::from_bytes(b"ga\xffme"));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join(std::ffi::OsStr::from_bytes(b"cl\xfep.mp4"));
    std::fs::write(&f, "x").unwrap();
    trash_in(&t, &f).unwrap();
    assert!(!f.exists());
    let info = std::fs::read_dir(t.join("info"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    let info = std::fs::read_to_string(info.path()).unwrap();
    assert!(info.contains("/ga%FFme/cl%FEp.mp4\n"), "{info}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_name_as_long_as_the_file_system_takes_can_be_trashed() {
    let d = tmp("long");
    let t = d.join("Trash");
    // 255 bytes, cut inside a three-byte character unless the cut is by character
    let name = format!("a{}xx.mp4", "\u{3042}".repeat(82));
    assert_eq!(name.len(), 253);
    let f = d.join(&name);
    for body in ["one", "two"] {
        std::fs::write(&f, body).unwrap();
        trash_in(&t, &f).unwrap();
        assert!(!f.exists());
    }
    let mut got: Vec<String> = std::fs::read_dir(t.join("files"))
        .unwrap()
        .map(|e| std::fs::read_to_string(e.unwrap().path()).unwrap())
        .collect();
    got.sort();
    assert_eq!(got, ["one", "two"]);
    for e in std::fs::read_dir(t.join("files")).unwrap() {
        let n = e.unwrap().file_name().into_string().unwrap();
        assert!(n.ends_with(".mp4"), "{n}");
        assert!(t.join("info").join(format!("{n}.trashinfo")).is_file());
    }
    let _ = std::fs::remove_dir_all(&d);
}
