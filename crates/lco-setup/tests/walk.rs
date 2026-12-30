//! The wizard walked through on made-up PCs, without a window.
//!
//! SPDX-License-Identifier: GPL-3.0-only

use lco_setup::demo::{self, Fake};
use lco_setup::facts::{Facts, KEPT};
use lco_setup::model::*;
use lco_setup::wizard::Wizard;
use std::path::{Path, PathBuf};
use std::sync::Arc;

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
    fn look(&mut self) -> Vec<Effect> {
        let facts = Facts::gather(self.pc.as_ref());
        self.w.facts(facts)
    }
    fn page(&mut self, id: PageId) -> PageView {
        self.w.act(Action::Go(id));
        self.w.view()
    }
    fn row(&mut self, page: PageId, id: &str) -> RowView {
        rows(&self.page(page))
            .into_iter()
            .find(|r| r.id == id)
            .unwrap_or_else(|| panic!("no row {id} on {page:?}"))
    }
    /// Does what the line would do to the PC, then lets the wizard see it.
    fn carry_out(&mut self, line: &str, code: i32) -> Vec<Effect> {
        if code == 0 {
            apply(&self.pc, line);
        }
        assert!(self.w.ended(code).contains(&Effect::Look));
        self.look()
    }
}

fn rows(view: &PageView) -> Vec<RowView> {
    fn walk(items: &[Item], out: &mut Vec<RowView>) {
        for item in items {
            match item {
                Item::Row(r) => out.push(r.clone()),
                Item::Fold(f) => walk(&f.items, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    for b in &view.blocks {
        walk(&b.items, &mut out);
    }
    out
}

fn fed(effects: &[Effect]) -> Option<String> {
    effects.iter().find_map(|e| match e {
        Effect::Feed(line) => Some(line.clone()),
        _ => None,
    })
}

/// What each kind of command leaves behind.
fn apply(pc: &Fake, line: &str) {
    let words: Vec<&str> = line.split_whitespace().collect();
    if line == "sudo pacman -Syu" {
        pc.answer("checkupdates", 2, "");
    } else if line.starts_with("sudo sed ") {
        pc.file("/etc/pacman.conf", "[core]\n[extra]\n[multilib]\n");
        pc.answer("checkupdates", 2, "");
    } else if line.starts_with("sudo pacman -U ") {
        for path in &words[3..] {
            let file = path.rsplit('/').next().unwrap();
            let stem = file.strip_suffix(".pkg.tar.zst").unwrap();
            let (stem, _arch) = stem.rsplit_once('-').unwrap();
            let (stem, release) = stem.rsplit_once('-').unwrap();
            let (name, version) = stem.rsplit_once('-').unwrap();
            pc.package(&[&format!("{name} {version}-{release}")]);
            match name {
                "foyer-recorder" => pc.file("/usr/lib/lutris-console/gsr/gpu-screen-recorder", ""),
                "foyer-lutris" => pc.program(&["lutris"]),
                "foyer-presentmon" => {
                    pc.program(&["presentmon"]);
                    pc.file(
                        "/usr/share/vulkan/implicit_layer.d/VkLayer_presentmon.json",
                        "{}",
                    );
                }
                "foyer-aria2" => pc.file("/usr/lib/lutris-console/aria2c", ""),
                "foyer-ludusavi" => pc.program(&["ludusavi-smartsync"]),
                _ => {}
            }
        }
    } else if line.contains(" -S --needed ") {
        let at = words.iter().position(|w| *w == "--needed").unwrap() + 1;
        for name in words[at..].iter().filter(|w| !w.starts_with('-')) {
            pc.package(&[name]);
            let program = match *name {
                "steam" => "steam",
                "jq" => "jq",
                "ffmpeg" => "ffmpeg",
                "mpv" => "mpv",
                "fuse3" => "fusermount3",
                "flatpak" => "flatpak",
                "brave-origin-bin" => "brave-origin",
                "umu-launcher" => "umu-run",
                "spotify-launcher" => "spotify-launcher",
                "wine" => "wine",
                _ => continue,
            };
            pc.program(&[program]);
        }
        if words.contains(&"lib32-nvidia-utils") {
            pc.file("/usr/lib32/libGLX_nvidia.so.0", "");
        }
    } else if line.contains("--steam-addon") {
        pc.file(
            ".local/share/millennium/plugins/lutris-console/plugin.json",
            "{}",
        );
        pc.file(
            ".config/millennium/config.json",
            "{\"plugins\":{\"enabledPlugins\":[\"lutris-console\"]}}",
        );
    } else if line.starts_with("install -Dm755 ") {
        pc.file(".local/bin/SCSKiller-x86_64.AppImage", "scskiller");
    }
    // what remains are tests and Foyer's own steps: they are not needed for what follows
}

/// Runs everything that can be run, page after page, until nothing more can.
fn run_everything(walk: &mut Walk) -> Vec<String> {
    let mut ran: Vec<String> = Vec::new();
    loop {
        let before = ran.len();
        for page in PAGES {
            let ids: Vec<String> = rows(&walk.page(page))
                .iter()
                .map(|r| r.id.clone())
                .collect();
            for id in ids {
                let fx = walk.w.act(Action::Run(id));
                let Some(line) = fed(&fx) else { continue };
                let new = !ran.contains(&line);
                // a test this made-up PC cannot do is left as failed
                walk.carry_out(&line, 0);
                if new {
                    ran.push(line);
                }
            }
        }
        assert!(ran.len() < 200, "no end to it: {ran:?}");
        if ran.len() == before {
            return ran;
        }
    }
}

/// What only the user can do.
fn by_hand(pc: &Fake) {
    pc.file(
        ".local/share/Steam/steamapps/appmanifest_1.acf",
        "\"StateFlags\"  \"4\"\n",
    );
    pc.file(
        ".local/share/Steam/config/loginusers.vdf",
        "\"AccountName\"  \"player\"\n",
    );
    pc.file(".config/millennium/config.json", "{}");
    pc.file(".local/share/lutris/pga.db", "library");
}

#[test]
fn everything_comes_in_order_and_nothing_waits_for_itself() {
    for (name, pc) in [
        ("fresh", demo::fresh()),
        ("half", demo::half()),
        ("gnome", demo::gnome()),
    ] {
        let mut walk = Walk::new(pc);
        run_everything(&mut walk);
        by_hand(&walk.pc);
        walk.look();
        run_everything(&mut walk);
        for (page, id) in [
            (PageId::YourPc, "pc.updates"),
            (PageId::Lutris, "lutris.ours"),
            (PageId::Lutris, "lutris.umu"),
            (PageId::Lutris, "lutris.uses"),
            (PageId::Steam, "steam.steam"),
            (PageId::SteamAddon, "addon.millennium"),
            (PageId::Recording, "record.ours"),
            (PageId::PresentMon, "pm.ours"),
        ] {
            assert_eq!(walk.row(page, id).state, State::Ready, "{name} {id}");
        }
        for page in PAGES {
            for r in rows(&walk.page(page)) {
                if r.state == State::Waiting {
                    println!("{name} still waits: {} [{}]", r.id, r.word);
                }
            }
        }
    }
}

fn check_line(line: &str) {
    for bad in ["-Sy ", "--noconfirm", "curl"] {
        assert!(!line.contains(bad), "{line}");
    }
    assert!(!line.chars().any(char::is_control), "{line:?}");
    let out = std::process::Command::new("bash")
        .args(["-n", "-c", line])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{line}: {:?}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn rules_on_every_page_of_every_pc() {
    let mut empty = demo::fresh();
    empty.strip_image();
    empty.image = None;
    empty.appimage = None;
    let mut all: Vec<Fake> = demo::NAMES
        .into_iter()
        .map(|n| match n {
            "half" => demo::half(),
            "done" => demo::done(),
            "updated" => demo::updated(),
            "normal" => demo::normal(),
            "gnome" => demo::gnome(),
            "ubuntu" => demo::ubuntu(),
            _ => demo::fresh(),
        })
        .collect();
    all.push(empty);
    for pc in all {
        let mut walk = Walk::new(pc);
        for page in PAGES {
            let view = walk.page(page);
            assert!(!view.title.is_empty());
            for row in rows(&view) {
                assert!(!row.name.is_empty() && !row.why.is_empty(), "{}", row.id);
                assert!(!row.word.is_empty(), "{}", row.id);
                assert!(
                    !row.why.contains('!') && !row.name.contains('!'),
                    "{}",
                    row.id
                );
                if let Some(line) = &row.command {
                    check_line(line);
                }
            }
            for line in fed(&walk.w.act(Action::RunAll)).into_iter() {
                check_line(&line);
                walk.carry_out(&line, 1);
            }
        }
    }
}

#[test]
fn a_build_without_packages_says_so() {
    let pc = demo::fresh();
    pc.strip_image();
    let mut walk = Walk::new(pc);
    for (page, id) in [
        (PageId::Lutris, "lutris.ours"),
        (PageId::Recording, "record.ours"),
        (PageId::PresentMon, "pm.ours"),
        (PageId::ScsKiller, "scsk.ours"),
    ] {
        let row = walk.row(page, id);
        assert_eq!(row.state, State::Unavailable, "{id}");
        assert_eq!(row.word, "Not in this version", "{id}");
        assert!(row.command.is_none());
    }
}

#[test]
fn one_command_for_all_then_ours_and_a_failure_stops() {
    let mut walk = Walk::new(demo::fresh());
    // the updates go first
    walk.page(PageId::YourPc);
    let line = fed(&walk.w.act(Action::RunAll)).unwrap();
    assert_eq!(line, "sudo pacman -Syu");
    assert!(walk.w.closing().is_some());
    walk.w.asking(true);
    assert_eq!(walk.w.terminal().status, "Waiting for you");
    walk.w.asking(false);
    let next = fed(&walk.carry_out(&line, 0)).expect("goes on with the driver");
    assert!(next.starts_with("sudo pacman -S --needed "), "{next}");
    assert!(fed(&walk.carry_out(&next, 0)).is_none());

    walk.page(PageId::Lutris);
    let repo = fed(&walk.w.act(Action::RunAll)).unwrap();
    assert!(
        repo.starts_with("sudo pacman -S --needed umu-launcher "),
        "{repo}"
    );
    let ours = fed(&walk.carry_out(&repo, 0)).expect("then ours");
    assert_eq!(
        ours,
        "sudo pacman -U ~/.cache/foyer-setup/foyer-lutris-0.5.23-3-any.pkg.tar.zst"
    );
    // copied out of the image before the line was fed
    let copy = walk
        .pc
        .text(".cache/foyer-setup/foyer-lutris-0.5.23-3-any.pkg.tar.zst");
    assert_eq!(copy.as_deref(), Some("foyer-lutris-0.5.23-3-any"));

    // a transaction is never cut off
    assert!(!walk.w.act(Action::Stop).contains(&Effect::Interrupt));
    assert!(fed(&walk.carry_out(&ours, 1)).is_none());
    let row = walk.row(PageId::Lutris, "lutris.ours");
    assert_eq!(row.word, "Did not work");
    assert!(row.command.is_some(), "it can be tried again");
}

#[test]
fn what_runs_well_but_tests_badly_is_not_ready() {
    let pc = demo::half();
    pc.up_to_date();
    let mut walk = Walk::new(pc);
    walk.page(PageId::Lutris);
    let line = fed(&walk.w.act(Action::Run("lutris.umu".into()))).unwrap();
    // exit code 0, and nothing changed
    walk.w.ended(0);
    walk.look();
    assert_eq!(walk.w.terminal().head, "It ran, and the test still fails");
    let row = walk.row(PageId::Lutris, "lutris.umu");
    assert_eq!(row.word, "Not ready");
    assert_eq!(row.command.as_deref(), Some(line.as_str()));
}

#[test]
fn everything_refused_still_reaches_the_end() {
    let mut walk = Walk::new(demo::fresh());
    for page in PAGES {
        walk.w.act(Action::Go(page));
        if walk.w.view().footer.skip {
            walk.w.act(Action::Skip);
            assert!(walk.w.view().skipped.is_some(), "{page:?}");
        }
        if walk.w.view().skipped.is_some() {
            assert!(fed(&walk.w.act(Action::RunAll)).is_none(), "{page:?}");
        }
        walk.w.ended(130);
        walk.look();
    }
    let finish = walk.page(PageId::Finish);
    assert_eq!(finish.title, "Not ready yet");
    assert!(
        rows(&finish)
            .iter()
            .any(|r| r.id == "end.record" && r.word == "Skipped")
    );
    // remembered for the next start
    let mut again = Wizard::new(walk.pc.clone());
    again.facts(Facts::gather(walk.pc.as_ref()));
    again.act(Action::Go(PageId::Recording));
    assert!(again.view().skipped.is_some());
    again.act(Action::Unskip);
    assert!(again.view().skipped.is_none());
}

#[test]
fn a_long_time_user_loses_nothing_by_walking_through() {
    let mut walk = Walk::new(demo::done());
    let files = [
        ".config/lutris-console/config.toml",
        ".local/share/lutris-console/nxe/settings.toml",
        ".config/lutris-console/igdb.toml",
        ".local/share/lutris/steamgrid/config.json",
    ];
    let before: Vec<_> = files.iter().map(|f| walk.pc.text(f)).collect();
    for _ in PAGES {
        let fx = walk.w.act(Action::Next);
        assert!(fed(&fx).is_none());
    }
    assert_eq!(walk.w.view().id, PageId::Finish);
    assert_eq!(walk.w.view().title, "Ready to play");
    let after: Vec<_> = files.iter().map(|f| walk.pc.text(f)).collect();
    assert_eq!(before, after);
    let ok = ["setup.json", "setup-done"];
    for (path, _) in walk.pc.written() {
        assert!(ok.iter().any(|n| path.ends_with(n)), "wrote {path:?}");
    }
    // the copy the menu starts, not the download
    let fx = walk.w.act(Action::OpenFoyer);
    let start = |file: &str| Effect::Start(vec![format!("/demo/home/{file}"), "--foyer".into()]);
    assert_eq!(fx, [start(KEPT), Effect::Quit]);
    let mut walk = Walk::new(demo::done());
    walk.pc.file(KEPT, "an older one that was kept");
    walk.look();
    let fx = walk.w.act(Action::OpenFoyer);
    assert_eq!(fx, [start("Downloads/Foyer.AppImage"), Effect::Quit]);
}

#[test]
fn only_what_was_changed_is_written() {
    let mut walk = Walk::new(demo::done());
    walk.page(PageId::Behave);
    walk.w.act(Action::Switch("online".into(), false));
    walk.w.act(Action::Next);
    let text = walk.pc.text(".config/lutris-console/config.toml").unwrap();
    assert!(
        text.starts_with("# mine\noutput = \"DP-2\"   # the television\n"),
        "{text}"
    );
    assert!(text.contains("online_details = false"), "{text}");
    assert!(!text.contains("take_focus"), "{text}");
}

#[test]
fn someone_new_starts_with_background_recording_off() {
    let config = |walk: &Walk| {
        let text = walk.pc.text(".config/lutris-console/config.toml");
        text.unwrap_or_default()
    };
    let mut walk = Walk::new(demo::fresh());
    walk.page(PageId::Recording);
    walk.w.act(Action::Next);
    assert!(!config(&walk).contains("share_recording"));
    // and on when it is asked for
    walk.page(PageId::Recording);
    walk.w.act(Action::Switch("record".into(), true));
    walk.w.act(Action::Next);
    assert!(config(&walk).contains("share_recording = true"));
}

/// Theme music from the net is searched for by the name of every game: it waits until somebody asks for it.
#[test]
fn someone_new_starts_without_music_from_the_net() {
    let nxe = |walk: &Walk| {
        let text = walk
            .pc
            .text(".local/share/lutris-console/nxe/settings.toml");
        text.unwrap_or_default()
    };
    let mut walk = Walk::new(demo::fresh());
    walk.page(PageId::Behave);
    walk.w.act(Action::Next);
    assert!(!nxe(&walk).contains("game-themes"), "{}", nxe(&walk));
    walk.page(PageId::Behave);
    walk.w.act(Action::Switch("music".into(), true));
    walk.w.act(Action::Next);
    assert!(
        nxe(&walk).contains("game-themes-online = true"),
        "{}",
        nxe(&walk)
    );
}

#[test]
fn nothing_is_written_while_foyer_runs() {
    let pc = demo::done();
    pc.lock(".local/share/lutris-console/app.lock");
    let mut walk = Walk::new(pc);
    walk.page(PageId::Behave);
    walk.w.act(Action::Switch("online".into(), false));
    let before = walk.pc.text(".config/lutris-console/config.toml");
    let fx = walk.w.act(Action::Next);
    assert!(matches!(fx.first(), Some(Effect::Toast(_))), "{fx:?}");
    assert_eq!(walk.w.view().id, PageId::Behave);
    walk.w.act(Action::Next);
    assert_eq!(walk.w.view().id, PageId::Finish);
    assert_eq!(walk.pc.text(".config/lutris-console/config.toml"), before);
}

#[test]
fn keys_go_into_their_files_and_nowhere_else() {
    const KEY: &str = "Zq9mSecretKey1234567";
    let mut walk = Walk::new(demo::fresh());
    walk.page(PageId::Extras);
    let typed = Action::Typed("sgdb".into(), Secret(format!(" {KEY} ")));
    assert!(!format!("{typed:?}").contains(KEY));
    let mut said = format!("{:?}", walk.w.act(typed));
    for id in ["igdb.id", "igdb.secret"] {
        said += &format!(
            "{:?}",
            walk.w.act(Action::Typed(id.into(), Secret(KEY.into())))
        );
    }
    walk.look();
    for page in PAGES {
        said += &format!("{:?}{:?}", walk.page(page), walk.w.terminal());
    }
    said += &format!("{:?}", Facts::gather(walk.pc.as_ref()));
    assert!(!said.contains(KEY), "the key shows somewhere");
    let written = walk.pc.written();
    for file in ["steamgrid/config.json", "lutris-console/igdb.toml"] {
        let (_, mode) = written.iter().find(|(p, _)| p.ends_with(file)).expect(file);
        assert_eq!(*mode, 0o600);
    }
    // a line that is not a key writes nothing
    let n = written.len();
    walk.w
        .act(Action::Typed("sgdb".into(), Secret("rm -rf ~\n; x".into())));
    assert_eq!(walk.pc.written().len(), n);
}

#[test]
fn an_odd_image_path_never_reaches_the_shell_raw() {
    for (folder, fed_at_all) in [
        ("/tmp/it's a $(touch x) `y`", true),
        ("/tmp/two\nlines", false),
    ] {
        let mut pc = demo::fresh();
        pc.image = Some(PathBuf::from(folder));
        // "Keep Foyer" names the file, which may sit in an odd folder too
        pc.appimage = Some(PathBuf::from(format!("{folder}/Foyer.AppImage")));
        pc.file(
            &format!("{folder}/usr/share/foyer-setup/SCSKiller-x86_64.AppImage"),
            "scskiller",
        );
        let mut walk = Walk::new(pc);
        for (page, id) in [
            (PageId::ScsKiller, "scsk.ours"),
            (PageId::Finish, "end.keep"),
        ] {
            walk.page(page);
            let line = fed(&walk.w.act(Action::Run(id.into())));
            assert_eq!(line.is_some(), fed_at_all, "{folder:?} {id}");
            if let Some(line) = line {
                check_line(&line);
                // the shell reads the path back as one word, running nothing inside it
                let first = line.strip_prefix("install -Dm755 ").unwrap_or(&line);
                let out = std::process::Command::new("bash")
                    .args(["-c", &format!("set -- {first}; printf %s \"$1\"")])
                    .current_dir("/")
                    .output()
                    .unwrap();
                assert!(
                    String::from_utf8_lossy(&out.stdout).starts_with(folder),
                    "{line}"
                );
                walk.carry_out(&line, 0);
            }
        }
    }
}

#[test]
fn controller_tests_say_what_was_heard() {
    let mut walk = Walk::new(demo::half());
    walk.page(PageId::Controllers);
    let fx = walk.w.act(Action::PadTest {
        home: false,
        on: true,
    });
    assert_eq!(fx, [Effect::Listen(true)]);
    walk.w.pad("Test Pad", false);
    assert!(format!("{:?}", walk.w.view()).contains("Heard: Test Pad."));
    // leaving the page ends it
    assert!(walk.w.act(Action::Next).contains(&Effect::Listen(false)));
}

/// The copy in ~/Applications updates itself, and then the old download is started again.
#[test]
fn a_copy_that_is_newer_than_this_file_is_kept() {
    let copy = Path::new("/demo/home").join(KEPT);
    let size = demo::done().text("Downloads/Foyer.AppImage").unwrap().len();
    let kept_when = |answers: &[(String, i32, &str)]| {
        let pc = demo::done();
        // two versions may be of the same size
        pc.file(KEPT, &"x".repeat(size));
        for (asked, code, out) in answers {
            pc.answer(asked, *code, out);
        }
        Facts::gather(&pc).kept
    };
    let plain = format!("{} --version", copy.display());
    let kept = |says: Option<(i32, &str)>| {
        let says = says.map(|(code, out)| (plain.clone(), code, out));
        kept_when(says.as_slice())
    };
    assert!(Facts::gather(&demo::done()).kept, "this very file");
    assert!(!kept(None), "it does not answer");
    assert!(kept(Some((0, "lutris-console 99.10.1\n"))));
    assert!(!kept(Some((1, "lutris-console 99.10.1\n"))));
    let this = env!("CARGO_PKG_VERSION");
    for old in ["0.1.0", "0.1", this, &format!("{this}-rc.1"), "x"] {
        let says = format!("lutris-console {old}\n");
        assert!(!kept(Some((0, &says))), "{old}");
    }
    assert!(kept(Some((0, "lutris-console 99.0.0-rc.1\n"))));
    // where nothing can be mounted
    let cannot = (plain.clone(), 127, "Cannot mount AppImage\n");
    let unpacks = format!("env APPIMAGE_EXTRACT_AND_RUN=1 {plain}");
    let unpacks = (unpacks, 0, "lutris-console 99.10.1\n");
    assert!(!kept_when(std::slice::from_ref(&cannot)));
    assert!(kept_when(&[cannot, unpacks]));
}
