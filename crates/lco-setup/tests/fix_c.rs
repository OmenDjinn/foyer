//! Recording, shaders, extras and keys: one test for each fault of this part, on made-up PCs.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use lco_setup::demo::{self, Fake};
use lco_setup::facts::Facts;
use lco_setup::model::*;
use lco_setup::wizard::Wizard;
use std::sync::Arc;

const VENDOR: &str = "/sys/class/drm/card1/device/vendor";
const NVIDIA_PROC: &str = "/proc/driver/nvidia/version";
const RECORDER: &str = "/usr/lib/lutris-console/gsr/gpu-screen-recorder";
const TEST_CLIP: &str = ".cache/foyer-setup/test.mp4";

struct Walk {
    pc: Arc<Fake>,
    w: Wizard,
}

impl Walk {
    fn new(pc: Fake) -> Walk {
        let pc = Arc::new(pc);
        let w = Wizard::new(pc.clone());
        let mut walk = Walk { pc, w };
        walk.look();
        walk
    }
    fn look(&mut self) {
        let facts = Facts::gather(self.pc.as_ref());
        self.w.facts(facts);
    }
    fn page(&mut self, id: PageId) -> PageView {
        self.w.act(Action::Go(id));
        self.w.view()
    }
    fn find(&mut self, page: PageId, id: &str) -> Option<RowView> {
        rows(&self.page(page)).into_iter().find(|r| r.id == id)
    }
    fn row(&mut self, page: PageId, id: &str) -> RowView {
        self.find(page, id)
            .unwrap_or_else(|| panic!("no row {id} on {page:?}"))
    }
}

fn items(view: &PageView) -> Vec<Item> {
    fn walk(list: &[Item], out: &mut Vec<Item>) {
        for item in list {
            out.push(item.clone());
            if let Item::Fold(f) = item {
                walk(&f.items, out);
            }
        }
    }
    let mut out = Vec::new();
    for b in &view.blocks {
        walk(&b.items, &mut out);
    }
    out
}

fn rows(view: &PageView) -> Vec<RowView> {
    items(view)
        .into_iter()
        .filter_map(|i| match i {
            Item::Row(r) => Some(r),
            _ => None,
        })
        .collect()
}

/// The lines of one fold, rows and text, as one string.
fn fold(view: &PageView, id: &str) -> String {
    items(view)
        .into_iter()
        .find_map(|i| match i {
            Item::Fold(f) if f.id == id => Some(format!("{:?}", f.items)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no fold {id}"))
}

#[test]
fn a_program_that_does_not_start_is_not_ready() {
    let pc = demo::done();
    // updates still to install: they may be the cure
    pc.answer("checkupdates", 0, "mesa 1 -> 2\n");
    pc.answer(&format!("{RECORDER} --version"), 127, "");
    pc.answer("aria2c --version", 127, "");
    pc.answer("presentmon --version", 1, "");
    pc.answer("ludusavi-smartsync --version", 127, "");
    let mut walk = Walk::new(pc);
    for (page, id) in [
        (PageId::Recording, "record.ours"),
        (PageId::Extras, "x.aria2"),
        (PageId::PresentMon, "pm.ours"),
        (PageId::Saves, "saves.ludusavi"),
    ] {
        let row = walk.row(page, id);
        assert_eq!(row.word, "Does not start", "{row:?}");
        assert_eq!(row.why, "Install System updates, then check again.");
        assert_eq!(row.command, None, "{row:?}");
    }
}

#[test]
fn programs_that_start_are_ready() {
    let mut walk = Walk::new(demo::done());
    for (page, id) in [
        (PageId::Recording, "record.ours"),
        (PageId::Extras, "x.aria2"),
        (PageId::PresentMon, "pm.ours"),
        (PageId::Saves, "saves.ludusavi"),
    ] {
        assert_eq!(walk.row(page, id).state, State::Ready, "{id}");
    }
}

#[test]
fn scskiller_is_offered_on_intel() {
    // its Linux build compiles on Intel with Mesa, so nothing is taken away
    let pc = demo::fresh();
    pc.file(VENDOR, "0x8086\n");
    let mut walk = Walk::new(pc);
    let row = walk.row(PageId::ScsKiller, "scsk.ours");
    assert_ne!(row.state, State::Unavailable, "{row:?}");
}

#[test]
fn intel_graphics_get_a_video_driver_row() {
    let pc = demo::fresh();
    pc.file(VENDOR, "0x8086\n");
    pc.up_to_date();
    let row = Walk::new(pc).row(PageId::Recording, "record.intel");
    assert_eq!(
        row.command.as_deref(),
        Some("sudo pacman -S --needed intel-media-driver"),
        "{row:?}"
    );
    assert!(row.why.contains("Older ones cannot record"), "{row:?}");

    for driver in ["iHD_drv_video.so", "i965_drv_video.so"] {
        let pc = demo::fresh();
        pc.file(VENDOR, "0x8086\n");
        pc.file(&format!("/usr/lib/dri/{driver}"), "");
        let row = Walk::new(pc).row(PageId::Recording, "record.intel");
        assert_eq!(row.state, State::Ready, "{row:?}");
    }
    let none = Walk::new(demo::fresh()).find(PageId::Recording, "record.intel");
    assert!(none.is_none(), "no Intel chip, no row: {none:?}");
}

/// The test row's command on a made-up PC whose recorder is the copy in the home folder.
fn record_line(config: &str) -> String {
    let pc = demo::done();
    pc.delete(TEST_CLIP);
    pc.delete(RECORDER);
    pc.file(".local/lib/lutris-console/gsr/gpu-screen-recorder", "");
    let home = lco_setup::host::Host::home(&pc);
    pc.answer(
        &format!(
            "{}/.local/lib/lutris-console/gsr/gpu-screen-recorder --version",
            home.display()
        ),
        0,
        "6.2.2",
    );
    if !config.is_empty() {
        pc.file(".config/lutris-console/config.toml", config);
    }
    let row = Walk::new(pc).row(PageId::Recording, "record.test");
    row.command.clone().unwrap_or_else(|| panic!("{row:?}"))
}

/// Runs the line in an empty home with a stand-in recorder that only manages `codecs`.
/// Gives: did it pass, what the recorder was asked, was the clip played.
fn run_line(line: &str, codecs: &str) -> (bool, String, bool) {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let program = |path: &str, text: &str| {
        let path = home.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, format!("#!/bin/sh\n{text}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    };
    program(
        ".local/lib/lutris-console/gsr/gpu-screen-recorder",
        &format!(
            "echo \"$*\" >> \"$HOME/asked\"\nout=; k=\nwhile [ $# -gt 0 ]; do case $1 in -o) out=$2;; -k) k=$2;; esac; shift; done\ncase ' {codecs} ' in *\" $k \"*) echo clip > \"$out\";; *) exit 54;; esac"
        ),
    );
    program("bin/mpv", "touch \"$HOME/played\"");
    let path = format!("{}:/usr/bin:/bin", home.join("bin").display());
    let status = std::process::Command::new("sh")
        .args(["-c", line])
        .env_clear()
        .env("HOME", home)
        .env("PATH", path)
        .stdout(std::process::Stdio::null())
        .status()
        .unwrap();
    let asked = std::fs::read_to_string(home.join("asked")).unwrap_or_default();
    (status.success(), asked, home.join("played").exists())
}

#[test]
fn the_five_second_test_records_the_way_foyer_does() {
    let line = record_line("");
    let (ok, asked, played) = run_line(&line, "hevc_vulkan hevc h264");
    assert!(ok && played, "{line}");
    assert!(
        asked.contains("-c mp4 -k hevc_vulkan -a default_output -o"),
        "{asked}"
    );
    assert_eq!(asked.lines().count(), 1, "{asked}");

    // the same second try as Foyer's
    let (ok, asked, _) = run_line(&line, "hevc");
    assert!(ok, "{asked}");
    assert!(
        asked.lines().nth(1).unwrap().contains("-k hevc -a"),
        "{asked}"
    );

    // a card with neither fails, even though it could do H.264
    let (ok, asked, played) = run_line(&line, "h264");
    assert!(!ok && !played, "{asked}");
    assert!(line.contains("did not work"), "{line}");
}

#[test]
fn the_test_takes_the_sound_that_is_set() {
    let line = record_line("share_mic = true\n");
    let (_, asked, _) = run_line(&line, "hevc_vulkan");
    assert!(
        asked.contains("-a default_output|default_input "),
        "{asked}"
    );
    let line = record_line("share_sound = \"none\"\n");
    let (_, asked, _) = run_line(&line, "hevc_vulkan");
    assert!(!asked.contains(" -a "), "{asked}");
}

#[test]
fn the_keys_come_with_their_steps() {
    let view = Walk::new(demo::fresh()).page(PageId::Extras);
    let art = fold(&view, "artwork");
    assert!(art.contains("Sign in with your Steam account"), "{art}");
    let details = fold(&view, "details");
    for word in ["http://localhost", "Application Integration", "New Secret"] {
        assert!(details.contains(word), "{word}: {details}");
    }
    let nexus = fold(&view, "nexus");
    assert!(nexus.contains("Settings, then Nexus Mods"), "{nexus}");
    assert!(!nexus.contains("not offered"), "{nexus}");
}

#[test]
fn a_new_nvidia_driver_asks_for_a_restart() {
    let restart = |pc: &Fake| Facts::gather(pc).system.restart;
    let pc = demo::fresh();
    assert!(!restart(&pc));
    pc.delete(NVIDIA_PROC);
    assert!(
        restart(&pc),
        "the card and the library are there, the driver is not loaded"
    );
    pc.delete("/usr/lib/libGLX_nvidia.so.0");
    assert!(!restart(&pc), "no driver yet: that is another row's to say");
    let pc = demo::fresh();
    pc.delete(NVIDIA_PROC);
    pc.file(VENDOR, "0x1002\n");
    assert!(!restart(&pc), "no NVIDIA card");
}

#[test]
fn extras_go_by_the_program_that_is_there() {
    // no package database knows these, as off Arch
    let pc = demo::fresh();
    pc.program(&["yt-dlp", "wpctl", "spectacle"]);
    let mut walk = Walk::new(pc);
    for id in ["x.ytdlp", "x.sound"] {
        assert_eq!(walk.row(PageId::Extras, id).state, State::Ready, "{id}");
    }
}
