use super::*;
use std::io::Write;

/// The size of the clips made here.
pub(crate) const SIZE: (u32, u32) = (640, 360);
/// Bars that spell the number of a picture, one bit each.
const BARS: u32 = 10;

/// A clip whose pictures say their own number, 60 a second but never quite in step (as the recorder's), a full one every
/// 120, with a sound that is different at every moment. `None` where `codec` does not work.
pub(crate) fn numbered(out: &Path, pictures: u32, codec: &str) -> Option<()> {
    numbered_with(out, pictures, codec, f64::from(pictures) / 60.0)
}

/// [`numbered`] with so many seconds of sound; 0: none at all.
pub(crate) fn numbered_with(out: &Path, pictures: u32, codec: &str, len: f64) -> Option<()> {
    let (w, h) = SIZE;
    let vulkan = codec == "hevc_vulkan";
    let mut c = ffmpeg();
    if vulkan {
        c.args(["-init_hw_device", "vulkan=vk", "-filter_hw_device", "vk"]);
    }
    c.args(["-f", "rawvideo", "-pix_fmt", "gray", "-r", "60"]);
    c.args(["-s", &format!("{w}x{h}"), "-i", "pipe:0"]);
    if len > 0.0 {
        c.args(["-f", "lavfi", "-t", &sec(len), "-i"]);
        c.arg("aevalsrc=0.4*sin(2*PI*(200*t+90*t*t)):s=48000:c=stereo");
    }
    let up = if vulkan { ",hwupload" } else { "" };
    // what the recorder says of its colours
    let colours = "setparams=range=tv:color_primaries=bt709:color_trc=bt709:colorspace=bt709:chroma_location=unspecified";
    // up to 3 ms late: picture n is at n / 60 + (n % 4) / 1000
    c.args([
        "-vf",
        &format!("settb=1/1000000,setpts='N*1000000/60+mod(N\\,4)*1000',format=nv12,{colours}{up}"),
    ]);
    c.args(["-map", "0:v", "-map", "1:a?"][..if len > 0.0 { 4 } else { 2 }].iter());
    c.args(["-fps_mode", "passthrough", "-enc_time_base:v", "1:1000000"]);
    c.args(["-c:v", codec, "-g", "120", "-bf", "0", "-b:v", "4M"]);
    if vulkan {
        c.args(["-rc_mode", "cbr", "-maxrate", "4M", "-bufsize", "4M"]);
        c.args([
            "-bsf:v",
            "hevc_metadata=tick_rate=60:num_ticks_poc_diff_one=1",
        ]);
        c.args(["-tag:v", "hev1", "-metadata", "gsr_video_bitrate=4000000"]);
        c.args(["-movflags", "+use_metadata_tags"]);
    } else {
        c.args(["-pix_fmt", "yuv420p", "-sc_threshold", "0"]);
    }
    c.args(["-video_track_timescale", "1000000"]);
    c.args(["-c:a", "libopus", "-b:a", "128k"]).arg(out);
    let mut child = c
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut to = child.stdin.take()?;
    for n in 0..pictures {
        let row: Vec<u8> = (0..w)
            .map(|x| {
                if n >> (x * BARS / w) & 1 == 1 {
                    235
                } else {
                    16
                }
            })
            .collect();
        if to.write_all(&row.repeat(h as usize)).is_err() {
            break;
        }
    }
    drop(to);
    child.wait().ok()?.success().then_some(())
}

/// The number a picture says: `px` is one of [`SIZE`] with `step` bytes a pixel, the first of them its brightness.
pub(crate) fn number_of(px: &[u8], step: usize) -> u32 {
    let (w, h) = SIZE;
    (0..BARS)
        .map(|b| {
            let x = (w * (2 * b + 1) / (2 * BARS)) as usize;
            let at = (h as usize / 2 * w as usize + x) * step;
            u32::from(px[at] > 125) << b
        })
        .sum()
}

/// Every number a clip shows, in order, and the time of each picture.
fn numbers(clip: &Path) -> (Vec<u32>, Vec<f64>) {
    let mut c = ffmpeg();
    c.arg("-i").arg(clip);
    c.args(["-map", "0:v:0", "-fps_mode", "passthrough"]);
    c.args(["-pix_fmt", "gray", "-f", "rawvideo", "pipe:1"]);
    let px = run(&mut c, Duration::from_secs(60)).unwrap();
    let one = (SIZE.0 * SIZE.1) as usize;
    let n = px.chunks_exact(one).map(|p| number_of(p, 1)).collect();
    (n, probe_packets(clip).unwrap().0)
}

/// The hash of every picture.
fn hashes(clip: &Path) -> Vec<String> {
    let mut c = ffmpeg();
    c.arg("-i").arg(clip);
    c.args(["-map", "0:v:0", "-fps_mode", "passthrough"]);
    c.args(["-f", "framemd5", "pipe:1"]);
    String::from_utf8(run(&mut c, Duration::from_secs(60)).unwrap())
        .unwrap()
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| l.rsplit(',').next().unwrap().trim().to_string())
        .collect()
}

/// The sound, one channel, from the first moment of the file's time on.
fn sound(clip: &Path) -> Vec<f32> {
    let mut c = ffmpeg();
    c.args(["-copyts", "-i"]).arg(clip);
    c.args(["-map", "0:a:0", "-af", "aresample=async=1:first_pts=0"]);
    c.args(["-ac", "1", "-ar", "48000", "-f", "f32le", "pipe:1"]);
    run(&mut c, Duration::from_secs(60))
        .unwrap()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f32::from_le_bytes(*b))
        .collect()
}

/// How many samples later than it should the sound of `part` is, which was cut out of `whole` at `at` seconds.
fn sound_late(whole: &[f32], part: &[f32], at: f64) -> i64 {
    const LAG: i64 = 1000;
    let (from, len) = (24_000, 6_000);
    let base = (at * 48_000.0).round() as i64 + from as i64;
    let score = |lag: i64| -> f32 {
        let a = &whole[(base - lag) as usize..][..len];
        a.iter().zip(&part[from..][..len]).map(|(a, b)| a * b).sum()
    };
    (-LAG..=LAG)
        .max_by(|a, b| score(*a).total_cmp(&score(*b)))
        .unwrap()
}

/// A folder of captures with one clip in it, under a name that needs care.
struct Kit {
    dir: tempfile::TempDir,
    clip: Capture,
}

impl Kit {
    fn new(pictures: u32, codec: &str, ext: &str) -> Option<Kit> {
        let dir = tempfile::tempdir().unwrap();
        let game = dir.path().join("Videos/Foyer/Some Game's 100%");
        std::fs::create_dir_all(&game).unwrap();
        let path = game.join(format!("Some Game's 100% 2026-12-25 08-17-00.{ext}"));
        numbered(&path, pictures, codec)?;
        Some(Kit {
            clip: look(&path),
            dir,
        })
    }

    fn trash(&self) -> PathBuf {
        self.dir.path().join("Trash")
    }

    /// The names in the folder of the game.
    fn names(&self) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(self.clip.path.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        v.sort();
        v
    }
}

fn look(path: &Path) -> Capture {
    let m = std::fs::metadata(path).unwrap();
    Capture {
        path: path.to_path_buf(),
        kind: Kind::Clip,
        game: "Some Game's 100%".into(),
        when: m.modified().unwrap(),
        len: None,
        size: m.len(),
    }
}

/// The second picture `n` of a numbered clip is shown at.
fn shown(n: u32) -> f64 {
    f64::from(n) / 60.0 + f64::from(n % 4) / 1000.0
}

fn index(pts: &[f64], keys: &[usize]) -> Index {
    Index {
        pts: pts.to_vec(),
        keys: keys.to_vec(),
        ..Index::default()
    }
}

#[test]
fn a_time_is_the_nearest_picture() {
    let ix = index(&[0.0, 0.017, 0.033, 0.050], &[0, 2]);
    for (t, n) in [
        (-1.0, 0),
        (0.0, 0),
        (0.008, 0),
        (0.009, 1),
        (0.0331, 2),
        (0.05, 3),
        (9.0, 3),
    ] {
        assert_eq!(ix.at(t), n, "{t}");
    }
    let late = Index {
        start: 1.0,
        ..index(&[1.0, 1.017, 1.033], &[0])
    };
    assert_eq!(late.at(0.017), 1, "a file whose time does not begin at 0");
    // after the last picture: when it ends
    assert!((ix.time(4) - 0.0666).abs() < 0.001);
    assert_eq!(ix.time(1), 0.017);
    assert_eq!(index(&[0.0], &[0]).time(1), 1.0 / 60.0);
    assert!(ix.in_order() && !index(&[0.0, 0.05, 0.03], &[0]).in_order());
}

#[test]
fn the_full_pictures_around_a_picture() {
    let ix = index(&[0.0; 10], &[0, 4, 8]);
    assert_eq!(
        [0, 1, 4, 5, 9].map(|n| ix.key_from(n, 10)),
        [0, 4, 4, 8, 10]
    );
    assert_eq!(ix.key_from(1, 3), 3, "none before the end");
    assert_eq!([0, 3, 4, 7, 9].map(|n| ix.key_before(n)), [0, 0, 4, 4, 8]);
}

#[test]
fn the_lines_of_ffprobe() {
    let (pts, keys) = packets("0.000000,K__\n0.016667,___\nN/A,___\n0.033333,K_\n\n");
    assert_eq!(pts, [0.0, 0.016667, 0.033333]);
    assert_eq!(keys, [0, 2]);
    assert_eq!(round_rate(19_990_347), 20_000_000);
    assert_eq!(round_rate(11_949_999), 11_900_000);
}

#[test]
fn the_headers_are_the_parameter_sets_and_nothing_else() {
    let (vps, sps, pps) = ([0x40, 1, 9, 1], [0x42, 1, 7], [0x44, 1, 5]);
    let stream = |order: [&[u8]; 3], slice: &[u8]| {
        let mut v = Vec::new();
        for u in order {
            v.extend([0, 0, 0, 1]);
            v.extend(u);
        }
        v.extend([0, 0, 1, 0x26, 1]);
        v.extend(slice);
        v
    };
    let a = parameter_sets(&stream([&vps, &sps, &pps], &[1, 2, 3]));
    assert_eq!(a, [vps.to_vec(), sps.to_vec(), pps.to_vec()]);
    // the order, the pictures and saying them twice make no difference
    let mut twice = stream([&pps, &vps, &sps], &[9]);
    twice.extend(stream([&vps, &sps, &pps], &[8]));
    assert_eq!(parameter_sets(&twice), a);
    let other = stream([&vps, &[0x42, 1, 8], &pps], &[1]);
    assert_ne!(parameter_sets(&other), a);
    assert!(parameter_sets(&[]).is_empty() && parameter_sets(&[0, 0, 1]).is_empty());
}

#[test]
fn the_name_of_a_part() {
    let name = |f: &str, n| {
        let p = part_name(&Path::new("/v/G").join(f), n);
        assert_eq!(p.parent(), Some(Path::new("/v/G")));
        p.file_name().unwrap().to_str().unwrap().to_string()
    };
    assert_eq!(
        name("G 2026-12-25 08-17-00.mp4", 1),
        "G 2026-12-25 08-17-00 (trim).mp4"
    );
    assert_eq!(name("a.mkv", 3), "a (trim 3).mkv");
    // a part of a part
    assert_eq!(name("a (trim).mp4", 2), "a (trim 2).mp4");
    assert_eq!(name("a (trim 12).mp4", 1), "a (trim).mp4");
    // names that only look like it
    assert_eq!(name("a (trimmed).mp4", 1), "a (trimmed) (trim).mp4");
    assert_eq!(name(" (trim).mp4", 1), " (trim) (trim).mp4");
    let long = name(&format!("{}.mp4", "\u{e9}".repeat(125)), 9999);
    assert!(
        long.len() <= 255 && long.ends_with(" (trim 9999).mp4"),
        "{long}"
    );
}

#[test]
fn only_dead_folders_of_ours_are_swept() {
    assert_eq!(owner(".trim-12-0"), Some(12));
    for other in [
        ".trim-12",
        ".trim-x-0",
        ".trim-12-x",
        "trim-12-0",
        ".trimmed-1-0",
    ] {
        assert_eq!(owner(other), None, "{other}");
    }
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    // no process has a number this high (the kernel's limit is 4194304)
    let dead = d.join(".trim-4294967-0");
    let ours = d.join(format!(".trim-{}-0", std::process::id()));
    for p in [&dead, &ours, &d.join(".trim-notes")] {
        std::fs::create_dir(p).unwrap();
        std::fs::write(p.join("head.mp4"), "x").unwrap();
    }
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("keep"), "x").unwrap();
    let link = d.join(".trim-4294967-1");
    std::os::unix::fs::symlink(outside.path(), &link).unwrap();
    let tmp = Tmp::new(d).unwrap();
    assert!(!dead.exists() && ours.exists() && d.join(".trim-notes").exists());
    assert!(
        outside.path().join("keep").exists(),
        "a link is not followed"
    );
    let made = tmp.0.clone();
    assert!(made.is_dir() && made != ours);
    drop(tmp);
    assert!(!made.exists());
}

#[test]
fn a_new_part_never_takes_the_place_of_a_file() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let trash = d.join("Trash");
    std::fs::write(d.join("a.mp4"), "old").unwrap();
    std::fs::write(d.join("a (trim).mp4"), "first").unwrap();
    std::fs::write(d.join("made"), "part").unwrap();
    let src = look(&d.join("a.mp4"));
    let p = publish(&src, &d.join("made"), Save::New, &trash).unwrap();
    assert_eq!(p, d.join("a (trim 2).mp4"));
    let read = |n: &str| std::fs::read_to_string(d.join(n)).unwrap();
    assert_eq!(
        (read("a.mp4"), read("a (trim).mp4")),
        ("old".into(), "first".into())
    );
    assert_eq!(read("a (trim 2).mp4"), "part");
    assert!(!trash.exists());
}

#[test]
fn a_part_takes_the_place_and_the_date_and_the_old_clip_is_in_the_trash() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let trash = d.join("Trash");
    let clip = d.join("a.mp4");
    std::fs::write(&clip, "the old clip").unwrap();
    let then = SystemTime::UNIX_EPOCH + Duration::from_millis(1_700_000_000_123);
    let f = std::fs::File::options().write(true).open(&clip).unwrap();
    f.set_modified(then).unwrap();
    std::fs::write(d.join("made"), "part").unwrap();
    let src = look(&clip);
    assert_eq!(
        publish(&src, &d.join("made"), Save::Replace, &trash),
        Ok(clip.clone())
    );
    assert_eq!(std::fs::read_to_string(&clip).unwrap(), "part");
    assert_eq!(look(&clip).when, then);
    let old = trash.join("files/a.mp4");
    assert_eq!(std::fs::read_to_string(&old).unwrap(), "the old clip");
    assert_eq!(look(&old).when, then);
    let info = std::fs::read_to_string(trash.join("info/a.mp4.trashinfo")).unwrap();
    assert!(
        info.contains(&format!("Path={}\n", clip.display())),
        "{info}"
    );
    // it is not the file that was looked at any more: nothing happens
    std::fs::write(d.join("made"), "again").unwrap();
    assert_eq!(
        publish(&src, &d.join("made"), Save::Replace, &trash),
        Err(Fail::Changed)
    );
    assert_eq!(std::fs::read_to_string(&clip).unwrap(), "part");
    assert_eq!(std::fs::read_dir(trash.join("files")).unwrap().count(), 1);
}

#[test]
fn the_output_of_a_program_may_be_longer_than_a_pipe() {
    let mut c = Command::new("sh");
    c.args([
        "-c",
        "head -c 3000000 /dev/zero; head -c 300000 /dev/zero >&2",
    ]);
    assert_eq!(
        run(&mut c, Duration::from_secs(10)).unwrap().len(),
        3_000_000
    );
    let mut c = Command::new("sh");
    c.args(["-c", "echo one >&2; echo two >&2; exit 3"]);
    let e = run(&mut c, Duration::from_secs(10)).unwrap_err();
    assert_eq!(e, "sh failed: two / one");
    let mut c = Command::new("sleep");
    c.arg("20");
    let t = Instant::now();
    assert!(
        run(&mut c, Duration::from_millis(50))
            .unwrap_err()
            .contains("timed out")
    );
    assert!(t.elapsed() < Duration::from_secs(5));
}

/// The real thing: every picture says its number.
#[test]
fn a_cut_is_exact_to_the_picture_and_the_sound_stays_in_step() {
    let Some(kit) = Kit::new(480, "hevc_vulkan", "mp4") else {
        eprintln!("skipped: no ffmpeg with hevc_vulkan here");
        return;
    };
    let (src, dir) = (&kit.clip, kit.clip.path.parent().unwrap());
    let before = std::fs::read(&src.path).unwrap();
    let (all, times) = numbers(&src.path);
    assert_eq!(all, (0..480).collect::<Vec<_>>());
    let whole = sound(&src.path);
    let old = hashes(&src.path);
    // in the middle of a group; from a full picture on; none inside; the last ones
    for (n, (a, b)) in [(37, 200), (120, 239), (130, 200), (301, 479)]
        .into_iter()
        .enumerate()
    {
        let cut = save(src, shown(a), shown(b), Save::New, &kit.trash()).unwrap();
        assert_eq!(cut.early, 0.0, "{a}-{b}");
        assert_eq!(cut.path, part_name(&src.path, n as u32 + 1));
        let (got, at) = numbers(&cut.path);
        assert_eq!(got, (a..=b).collect::<Vec<_>>(), "{a}-{b}");
        for (i, t) in at.iter().enumerate() {
            let want = times[a as usize + i] - times[a as usize];
            assert!(
                (t - want).abs() < 0.000_01,
                "{a}-{b}: picture {i} at {t}, not {want}"
            );
        }
        // from the next full picture on nothing was touched
        let key = a.next_multiple_of(120).min(b + 1);
        let new = hashes(&cut.path);
        let same = &old[key as usize..=b as usize];
        assert_eq!(&new[(key - a) as usize..], same, "{a}-{b}");
        let late = sound_late(&whole, &sound(&cut.path), times[a as usize]);
        assert!(
            late.abs() <= 12,
            "{a}-{b}: the sound is {late} samples late"
        );
    }
    // a part of a part
    let part = look(&part_name(&src.path, 1));
    let cut = save(
        &part,
        shown(41) - shown(37),
        shown(180) - shown(37),
        Save::New,
        &kit.trash(),
    );
    let cut = cut.unwrap();
    assert_eq!((cut.early, &cut.path), (0.0, &part_name(&src.path, 5)));
    assert_eq!(numbers(&cut.path).0, (41..=180).collect::<Vec<_>>());
    assert!(
        std::fs::read(&src.path).unwrap() == before,
        "the clip was changed"
    );
    assert!(!kit.trash().exists());
    assert_eq!(kit.names().len(), 6, "{:?}", kit.names());
    assert_eq!(captures_in(dir), 6);
}

fn captures_in(dir: &Path) -> usize {
    let videos = dir.parent().unwrap().parent().unwrap();
    crate::captures::scan_with(
        Path::new("/nowhere"),
        videos,
        None,
        99,
        Path::new("/nowhere"),
    )
    .len()
}

#[test]
fn a_replaced_clip_is_the_part() {
    let Some(kit) = Kit::new(300, "hevc_vulkan", "mp4") else {
        eprintln!("skipped: no ffmpeg with hevc_vulkan here");
        return;
    };
    let before = std::fs::read(&kit.clip.path).unwrap();
    let cut = save(
        &kit.clip,
        shown(100),
        shown(280),
        Save::Replace,
        &kit.trash(),
    )
    .unwrap();
    assert_eq!(
        cut,
        Cut {
            path: kit.clip.path.clone(),
            early: 0.0
        }
    );
    assert_eq!(numbers(&cut.path).0, (100..=280).collect::<Vec<_>>());
    let now = capture_of(&cut, &kit.clip).unwrap();
    assert_eq!((now.when, &now.game), (kit.clip.when, &kit.clip.game));
    assert_ne!(crate::captures::id(&now), crate::captures::id(&kit.clip));
    assert_eq!(kit.names().len(), 1);
    let old = kit
        .trash()
        .join("files")
        .join(kit.clip.path.file_name().unwrap());
    assert!(std::fs::read(old).unwrap() == before);
    // the clip that was looked at is gone
    let again = save(&kit.clip, 0.0, 1.0, Save::New, &kit.trash());
    assert_eq!(again, Err(Fail::Changed));
}

/// What the encoder here does not make: the start goes back to the full picture before it, and says so.
#[test]
fn a_clip_that_cannot_be_joined_starts_early() {
    for ext in ["mp4", "mkv"] {
        let Some(kit) = Kit::new(300, "libx264", ext) else {
            eprintln!("skipped: no ffmpeg with libx264 here");
            return;
        };
        let cut = save(&kit.clip, shown(150), shown(280), Save::New, &kit.trash()).unwrap();
        assert!(
            (cut.early - (shown(150) - shown(120))).abs() < 0.002,
            "{cut:?}"
        );
        assert_eq!(cut.path.extension(), kit.clip.path.extension());
        assert_eq!(numbers(&cut.path).0, (120..=280).collect::<Vec<_>>());
        // from a full picture on it is exact all the same
        let cut = save(&kit.clip, shown(120), shown(200), Save::New, &kit.trash()).unwrap();
        assert_eq!(cut.early, 0.0);
        assert_eq!(numbers(&cut.path).0, (120..=200).collect::<Vec<_>>());
        assert_eq!(kit.names().len(), 3, "{:?}", kit.names());
    }
}

#[test]
fn a_broken_clip_leaves_nothing_behind() {
    let dir = tempfile::tempdir().unwrap();
    let clip = dir.path().join("a.mp4");
    std::fs::write(&clip, "not a video").unwrap();
    let got = save(
        &look(&clip),
        0.0,
        1.0,
        Save::Replace,
        &dir.path().join("Trash"),
    );
    assert!(matches!(got, Err(Fail::Other(_))), "{got:?}");
    assert_eq!(std::fs::read_to_string(&clip).unwrap(), "not a video");
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[test]
fn the_filmstrip_goes_through_the_clip() {
    let dir = tempfile::tempdir().unwrap();
    let clip = dir.path().join("a.mp4");
    if numbered(&clip, 480, "libx264").is_none() {
        eprintln!("skipped: no ffmpeg with libx264 here");
        return;
    }
    let p = strip(&clip, 8.0).unwrap();
    assert_eq!((p.w, p.h, p.rgba.len()), (1920, 90, 1920 * 90 * 4));
    // the lowest bar of the second picture of the strip: the picture at one second, 60, an even number
    let dark = |x: usize, y: usize| p.rgba[(y * 1920 + x) * 4] < 60;
    assert!(dark(160 + 8, 45));
    assert!(p.rgba.as_chunks::<4>().0.iter().all(|c| c[3] == 255));
    assert!(strip(&clip, 0.0).is_err());
    assert!(strip(&dir.path().join("none.mp4"), 8.0).is_err());
}

/// A clip recorded without sound, of a game whose name would be read as an address.
#[test]
fn a_silent_clip_and_any_name_of_a_game_are_cut_too() {
    let dir = tempfile::tempdir().unwrap();
    for (n, (game, sound)) in [("What? #1 C# 100%", 5.0), ("It's: a 'game'", 0.0)]
        .into_iter()
        .enumerate()
    {
        let at = dir.path().join("Foyer").join(game);
        std::fs::create_dir_all(&at).unwrap();
        let clip = at.join(format!("{game} {n}.mp4"));
        if numbered_with(&clip, 300, "hevc_vulkan", sound).is_none() {
            eprintln!("skipped: no ffmpeg with hevc_vulkan here");
            return;
        }
        let trash = dir.path().join("Trash");
        for (a, b) in [(37, 200), (120, 250), (130, 200)] {
            let cut = save(&look(&clip), shown(a), shown(b), Save::New, &trash).unwrap();
            assert_eq!(cut.early, 0.0, "{game}");
            assert_eq!(numbers(&cut.path).0, (a..=b).collect::<Vec<_>>(), "{game}");
            let has = Index::read(&cut.path).unwrap().sound;
            assert_eq!(has, sound > 0.0, "{game}");
        }
        assert_eq!(std::fs::read_dir(&at).unwrap().count(), 4);
    }
}

/// Not a test of its own: the other end of [`through`], this test binary as the program that saves.
#[test]
fn saver_entry() {
    let Ok(n) = std::env::var("LCO_TRIM_ARGS") else {
        return;
    };
    let args: Vec<OsString> = (0..n.parse().unwrap())
        .map(|i| std::env::var_os(format!("LCO_TRIM_{i}")).unwrap())
        .collect();
    let told = std::env::var_os("LCO_TRIM_TOLD");
    if std::env::var_os("LCO_TRIM_GONE").is_some() {
        // nobody reads the answer (the harness itself would not survive a closed pipe)
        use std::os::fd::AsRawFd;
        let full = std::fs::File::options()
            .write(true)
            .open("/dev/full")
            .unwrap();
        // SAFETY: two descriptors that are open.
        unsafe { libc::dup2(full.as_raw_fd(), 1) };
    }
    std::process::exit(main(&args, |t| std::fs::write(told.unwrap(), t).unwrap()));
}

/// A command that takes the arguments of [`save_through`] and gives them to [`main`] in another process.
fn through(told: &Path) -> Command {
    let mut c = Command::new("bash");
    // the harness says lines of its own on stdout: the answer is what comes behind them
    c.arg("-c")
        .arg(
            r#"shift; i=0; for a in "$@"; do export "LCO_TRIM_$i=$a"; i=$((i+1)); done; export LCO_TRIM_ARGS=$i
               exec "$LCO_TRIM_EXE" --exact trim::tests::saver_entry --nocapture --test-threads=1 -q"#,
        )
        .arg("bash")
        .env("LCO_TRIM_EXE", std::env::current_exe().unwrap())
        .env("LCO_TRIM_TOLD", told);
    c
}

#[test]
fn a_process_of_its_own_saves_the_part() {
    let Some(kit) = Kit::new(300, "libx264", "mp4") else {
        eprintln!("skipped: no ffmpeg with libx264 here");
        return;
    };
    let told = kit.clip.path.with_file_name(".told");
    let job = |how: Save| {
        let (mut c, seen) = (through(&told), kit.clip.path.with_file_name(".answer"));
        let when = kit
            .clip
            .when
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap();
        c.arg(ARG)
            .arg(if how == Save::New { "new" } else { "replace" })
            .args([shown(120).to_string(), shown(200).to_string()])
            .args([kit.clip.size.to_string(), when.as_secs().to_string()])
            .arg(when.subsec_nanos().to_string())
            .args([&kit.trash(), &kit.clip.path]);
        (c, seen)
    };
    // its answer, behind what the harness says
    let (mut c, _) = job(Save::New);
    let out = c.output().unwrap().stdout;
    let at = out.windows(6).position(|w| w == b"saved ").unwrap();
    let cut = said(&out[at..]).unwrap();
    assert_eq!((&cut.path, cut.early), (&part_name(&kit.clip.path, 1), 0.0));
    assert_eq!(numbers(&cut.path).0, (120..=200).collect::<Vec<_>>());
    assert!(!told.exists(), "somebody was there to hear it");
    // whoever started it is gone before it is over: it goes on, and says it another way
    let (mut c, _) = job(Save::Replace);
    c.env("LCO_TRIM_GONE", "1").output().unwrap();
    assert_eq!(numbers(&kit.clip.path).0, (120..=200).collect::<Vec<_>>());
    assert_eq!(
        std::fs::read_to_string(&told).unwrap(),
        "Saved. The old clip is in the trash."
    );
    // the clip is another one now
    let (mut c, _) = job(Save::New);
    let out = c.output().unwrap().stdout;
    assert!(
        out.ends_with(b"changed\n"),
        "{:?}",
        String::from_utf8_lossy(&out)
    );
}

#[test]
fn an_answer_is_read_as_it_was_meant() {
    let path = PathBuf::from(OsStr::from_bytes(b"/a b/c\n\xff (trim).mp4"));
    for r in [
        Ok(Cut { path, early: 1.25 }),
        Err(Fail::Space),
        Err(Fail::Changed),
        Err(Fail::Other("two\nlines".into())),
    ] {
        assert_eq!(said(&answer(&r)), r);
    }
    for bad in [&b""[..], b"saved x\n/a", b"saved 0\n", b"hello"] {
        assert!(matches!(said(bad), Err(Fail::Other(_))));
    }
    let args = ["new", "1.5", "2.25", "10", "7", "9", "/t", "/a/b.mp4"];
    let args: Vec<OsString> = args.iter().map(OsString::from).collect();
    let (c, from, to, how, trash) = job(&args).unwrap();
    assert_eq!((from, to, how), (1.5, 2.25, Save::New));
    assert_eq!(
        (c.size, c.when),
        (10, SystemTime::UNIX_EPOCH + Duration::new(7, 9))
    );
    assert_eq!((c.path, trash), ("/a/b.mp4".into(), "/t".into()));
    assert!(job(&args[1..]).is_none());
}

#[test]
fn the_clip_that_is_cut_is_the_one_that_was_looked_at() {
    let dir = tempfile::tempdir().unwrap();
    let (clip, tmp) = (dir.path().join("a?.mp4"), dir.path().join("tmp"));
    std::fs::create_dir(&tmp).unwrap();
    std::fs::write(&clip, "the old one").unwrap();
    let src = look(&clip);
    // replaced by another program, as `Save::Replace` does it, or removed
    let held = hold(&src, &tmp).unwrap();
    std::fs::write(dir.path().join("b"), "the new one").unwrap();
    std::fs::rename(dir.path().join("b"), &clip).unwrap();
    assert_eq!(std::fs::read_to_string(&held).unwrap(), "the old one");
    std::fs::remove_file(&clip).unwrap();
    assert_eq!(std::fs::read_to_string(&held).unwrap(), "the old one");
    // it was already another one
    std::fs::remove_file(&held).unwrap();
    std::fs::write(&clip, "something else").unwrap();
    assert_eq!(hold(&src, &tmp), Err(Fail::Changed));
    std::fs::remove_file(&clip).unwrap();
    std::fs::remove_file(&held).unwrap();
    assert!(hold(&src, &tmp).is_err());
}
