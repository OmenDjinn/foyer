use super::*;
use std::time::Duration;

const LIST: &str = r#"---
name: "A: Game"
drives:
  drive-0: ""
backups:
  - name: backup-20261202T123206Z
    when: "2026-12-02T12:32:06.329678578Z"
    os: linux
    files:
      /g/one.sav:
        hash: aa
        size: 100
      /g/two.sav:
        hash: bb
        size: 50
    registry:
      hash: ~
    children:
      - name: backup-20261203T100000Z-diff
        when: "2026-12-03T10:00:00Z"
        os: linux
        files:
          /g/one.sav:
            hash: ab
            size: 120
          /g/two.sav: ~
          /g/three.sav:
            hash: cc
            size: 7
        registry:
          hash: ~
  - name: backup-20261205T100000Z.zip
    when: "2026-12-05T10:00:00Z"
    os: windows
    locked: true
    comment: before the boss
    files:
      /g/one.sav:
        hash: ab
        size: 120
      /g/three.sav:
        hash: cc
        size: 7
    registry:
      hash: r1
    children: []
"#;

fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("lco-shelf-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("A_ Game")).expect("a folder");
    std::fs::write(d.join("A_ Game/mapping.yaml"), LIST).expect("a list");
    d
}

#[test]
fn a_game_s_backups_are_read_from_its_list() {
    let d = folder("list");
    std::fs::write(d.join("A_ Game/backup-20261205T100000Z.zip"), [0u8; 33]).expect("a file");
    // what is no backup of a game does not count: a folder without a list, one that cannot be read, one without backups
    std::fs::create_dir_all(d.join("other")).expect("a folder");
    std::fs::create_dir_all(d.join("bad")).expect("a folder");
    std::fs::write(d.join("bad/mapping.yaml"), "name: [").expect("a file");
    std::fs::create_dir_all(d.join("none")).expect("a folder");
    std::fs::write(d.join("none/mapping.yaml"), "name: None\nbackups: []\n").expect("a file");
    let l = shelf(&d);
    assert_eq!(l.len(), 1);
    let k = &l[0];
    assert_eq!(k.title, "A: Game");
    let ids: Vec<&str> = k.copies.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "backup-20261205T100000Z.zip",
            "backup-20261203T100000Z-diff",
            "backup-20261202T123206Z"
        ]
    );
    // the newest: in a zip file, kept, with words on it; the registry is another one, the files are the same
    let c = &k.copies[0];
    assert_eq!((c.files, c.bytes, c.disk), (2, 127, 33));
    assert!(c.locked && c.comment == "before the boss" && c.os == "windows");
    let new = |new, changed, gone| Some(Diff { new, changed, gone });
    assert_eq!(c.diff, new(1, 0, 0));
    // a small one: laid over the whole one before it, and as big as what it holds itself
    let c = &k.copies[1];
    assert_eq!((c.files, c.bytes, c.disk), (2, 127, 127));
    assert_eq!(c.diff, new(1, 1, 1));
    let c = &k.copies[2];
    assert_eq!((c.files, c.bytes, c.disk, c.diff), (2, 150, 150, None));
    assert_eq!(c.at, 1_796_214_726);
    assert_eq!(k.disk(), 33 + 127 + 150);
    assert_eq!(shelf(&d.join("not there")), []);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_picture_is_the_one_of_the_last_save() {
    let d = folder("picture");
    let k = shelf(&d).remove(0);
    let id = "backup-20261202T123206Z";
    assert_eq!(picture(&k, id), None);
    let b = k.dir.join(id).join("drive-0/g");
    let put = |name: &str, size: usize, at: u64| {
        let p = b.join(name);
        std::fs::create_dir_all(p.parent().unwrap()).expect("a folder");
        std::fs::write(&p, vec![1u8; size]).expect("a file");
        let f = std::fs::File::options().write(true).open(&p).expect("open");
        f.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(at))
            .expect("a time");
        p
    };
    put("Save-1/screenshot.png", 20_000, 1000);
    let last = put("Save-2/screenshot.PNG", 20_000, 3000);
    // too small to be a view of the game, and no picture at all
    put("Save-3/icon.png", 900, 5000);
    put("Save-3/save.dat", 20_000, 6000);
    assert_eq!(picture(&k, id), Some((last, 3000)));
    // the name of a backup leads nowhere else
    for bad in ["", "..", "../x", "/etc"] {
        assert_eq!(picture(&k, bad), None, "{bad}");
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn two_partitions_of_one_drive_are_one_drive() {
    let d = std::env::temp_dir().join(format!("lco-drive-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let (dev, class) = (d.join("devices"), d.join("class"));
    std::fs::create_dir_all(&class).expect("a folder");
    // xda has two partitions, xdb is used whole, dm-7 is an encrypted one on xdb
    for (n, part) in [
        ("xda", ""),
        ("xda/xda1", "1"),
        ("xda/xda2", "2"),
        ("xdb", ""),
    ] {
        std::fs::create_dir_all(dev.join(n)).expect("a folder");
        if !part.is_empty() {
            std::fs::write(dev.join(n).join("partition"), part).expect("a file");
        }
        let name = n.rsplit('/').next().unwrap();
        std::os::unix::fs::symlink(dev.join(n), class.join(name)).expect("a link");
    }
    std::fs::create_dir_all(dev.join("dm-7/slaves/xdb")).expect("a folder");
    std::os::unix::fs::symlink(dev.join("dm-7"), class.join("dm-7")).expect("a link");
    let mounts = "\
22 1 0:30 /@ / rw,relatime shared:1 - btrfs /dev/xda1 rw,subvol=/@
23 22 0:30 /@home /home rw,relatime shared:2 - btrfs /dev/xda1 rw,subvol=/@home
24 22 8:2 / /mnt/my\\040games rw,relatime shared:3 - ext4 /dev/xda2 rw
25 22 8:16 / /mnt/other rw,relatime shared:4 - ext4 /dev/dm-7 rw
26 22 0:50 / /mnt/net rw,relatime shared:5 - nfs4 server:/games rw
27 22 0:51 / /tmp rw - tmpfs tmpfs rw
";
    let of = |p: &str| drive_in(mounts, &class, Path::new(p));
    let xda = Some("xda".to_string());
    assert_eq!(of("/home/me/.local/share"), xda);
    assert_eq!(of("/mnt/my games/Prefixes"), xda);
    assert_eq!(of("/etc"), xda);
    assert_eq!(of("/mnt/other/saves"), Some("xdb".into()));
    assert_eq!((of("/mnt/net/x"), of("/tmp/x")), (None, None));
    let _ = std::fs::remove_dir_all(&d);
}
