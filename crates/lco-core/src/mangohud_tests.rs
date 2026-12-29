use super::*;

/// A made-up `/proc` and home folder.
struct World {
    dir: tempfile::TempDir,
}

impl World {
    fn new() -> World {
        let w = World {
            dir: tempfile::tempdir().unwrap(),
        };
        std::fs::create_dir_all(w.config("")).unwrap();
        w
    }
    fn proc(&self) -> PathBuf {
        self.dir.path().join("proc")
    }
    fn home(&self) -> PathBuf {
        self.dir.path().join("home")
    }
    fn state(&self) -> PathBuf {
        self.home().join(".local/state/lutris-console")
    }
    fn config(&self, name: &str) -> PathBuf {
        self.home().join(".config/MangoHud").join(name)
    }
    fn write(&self, name: &str, text: &str) -> PathBuf {
        let f = self.config(name);
        std::fs::write(&f, text).unwrap();
        f
    }
    /// A process of a game with `env` beside HOME, `maps` as the names of its loaded files.
    fn process(&self, pid: u32, exe: &str, env: &[(&str, &str)], maps: &[&str]) {
        let d = self.proc().join(pid.to_string());
        std::fs::create_dir_all(&d).unwrap();
        let mut e = format!("HOME={}\0", self.home().display());
        for (k, v) in env {
            e.push_str(&format!("{k}={v}\0"));
        }
        std::fs::write(d.join("environ"), e).unwrap();
        let m: String = maps
            .iter()
            .map(|n| format!("7f00-7f01 r-xp 00000000 00:1f 77 {n}\n"))
            .collect();
        std::fs::write(d.join("maps"), m).unwrap();
        for n in maps {
            self.library(pid, n, "\0mangohud-reload-safe=1\0");
        }
        std::fs::write(d.join("statm"), format!("900 {pid} 1 1 0 1 0\n")).unwrap();
        std::fs::write(d.join("comm"), "game\n").unwrap();
        std::fs::write(d.join("cmdline"), format!("{exe}\0")).unwrap();
        self.stat(pid, 'S', 500);
        let _ = std::fs::remove_file(d.join("exe"));
        std::os::unix::fs::symlink(exe, d.join("exe")).unwrap();
        let _ = std::fs::remove_file(d.join("cwd"));
        std::os::unix::fs::symlink(self.home(), d.join("cwd")).unwrap();
    }
    /// The loaded file `name` as the process sees it, with `says` in it.
    fn library(&self, pid: u32, name: &str, says: &str) {
        let f = self.proc().join(format!("{pid}/root{name}"));
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        let _ = std::fs::remove_file(&f);
        std::fs::write(f, format!("\x7fELF\0MangoHud v0.8.4{says}more")).unwrap();
    }
    fn stat(&self, pid: u32, state: char, start: u64) {
        let zeros = "0 ".repeat(17);
        std::fs::write(
            self.proc().join(pid.to_string()).join("stat"),
            format!("{pid} (game) {state} 1 {zeros}{start} 0"),
        )
        .unwrap();
    }
    fn ends(&self, pid: u32) {
        std::fs::remove_dir_all(self.proc().join(pid.to_string())).unwrap();
    }
    fn look(&self, pids: &[u32]) -> Hud {
        look(&self.proc(), pids)
    }
    fn show(&self, pids: &[u32], on: bool) -> Result<(), String> {
        show(&self.proc(), pids, on, &self.state())
    }
    fn tidy(&self) -> usize {
        tidy(&self.proc(), &self.state())
    }
}

const HUD: &str = "/usr/lib/mangohud/libMangoHud.so";
const ON: (&str, &str) = ("MANGOHUD", "1");

fn text(f: &Path) -> String {
    std::fs::read_to_string(f).unwrap()
}

#[test]
fn only_a_game_that_really_has_it_has_a_row() {
    let w = World::new();
    w.write("MangoHud.conf", "fps\n");
    w.process(10, "/usr/bin/game", &[], &[HUD]);
    assert_eq!(w.look(&[10]), Hud::Absent, "nobody asked for it");
    w.process(10, "/usr/bin/game", &[("MANGOHUD", "0")], &[HUD]);
    assert_eq!(w.look(&[10]), Hud::Absent, "switched off");
    w.process(10, "/usr/bin/game", &[ON], &["/usr/lib/libc.so.6"]);
    assert_eq!(w.look(&[10]), Hud::Absent, "asked for, not loaded");
    // the `mangohud` command puts its shim in every process it starts, the shell too
    let shim = ("LD_PRELOAD", "/usr/lib/mangohud/libMangoHud_shim.so");
    w.process(
        10,
        "/usr/bin/bash",
        &[shim],
        &["/usr/lib/mangohud/libMangoHud_shim.so"],
    );
    assert_eq!(w.look(&[10]), Hud::Absent);
    w.process(
        11,
        "/usr/bin/glgame",
        &[shim],
        &[
            "/usr/lib/mangohud/libMangoHud_shim.so",
            "/usr/lib/mangohud/libMangoHud_opengl.so",
        ],
    );
    assert_eq!(w.look(&[10, 11]), Hud::Shown(true));
    // in Steam's container the same file has another path
    w.process(
        12,
        "/usr/bin/game",
        &[ON],
        &["/run/host/usr/lib/mangohud/libMangoHud.so"],
    );
    assert_eq!(w.look(&[12]), Hud::Shown(true));
    assert_eq!(w.look(&[]), Hud::Absent);
    assert_eq!(w.look(&[999]), Hud::Absent);
}

#[test]
fn shown_or_hidden_is_read_as_mangohud_reads_it() {
    for (t, shown) in [
        ("", true),
        ("fps\ngpu_stats\n", true),
        ("no_display\n", false),
        ("no_display #custom_command\n", false),
        ("  no_display = 1  \n", false),
        ("no_display=0\n", true),
        // strtol: a word is 0
        ("no_display=true\n", true),
        ("#no_display\n", true),
        ("no_display\nno_display=0\n", true),
        ("no_display=0\nno_display=1", false),
        ("no_display_x=1\n", true),
        ("preset=0\n", false),
        ("preset=0,1\nno_display=0\n", true),
        ("preset=-1,0\n", true),
        ("fps\r\nno_display\r\n", false),
    ] {
        assert_eq!(!Says::of_file(t.as_bytes()).hidden(), shown, "{t:?}");
    }
}

#[test]
fn a_switch_is_one_line_and_the_way_back_gives_the_same_file() {
    let files: [&[u8]; 8] = [
        b"",
        b"fps\n",
        b"fps",
        b"no_display\nfps\n",
        b"fps\nno_display",
        b"fps\n\n\n",
        b"fps\r\nno_display\r\n",
        b"\xff\xfe not text\nno_display\n",
    ];
    for own in files {
        let shown = !Says::of_file(own).hidden();
        for to in [!shown, shown, !shown] {
            let there = switched(own, to);
            assert_eq!(!Says::of_file(&there).hidden(), to);
            assert_eq!(without_line(&there), own, "{own:?}");
            // what the file says by itself needs no line
            assert_eq!(there == own, to == shown);
            // on and off again from there: never two lines
            let back = switched(&there, !to);
            assert_eq!(!Says::of_file(&back).hidden(), !to);
            assert_eq!(without_line(&back), own);
        }
    }
    // somebody added to the file in the meantime: that stays
    let mut more = switched(b"fps", false);
    more.extend_from_slice(b"\ngpu_stats\n");
    assert_eq!(without_line(&more), b"fps\ngpu_stats\n");
}

#[test]
fn the_file_is_the_one_mangohud_takes() {
    let w = World::new();
    let wine = "/opt/proton/bin/wine64-preloader";
    let file = |pid: u32| {
        let env = procinfo::read_environ(&w.proc(), pid).unwrap();
        settings_of(&w.proc(), pid, &env)
    };
    w.process(20, "/usr/bin/game", &[ON], &[HUD]);
    assert_eq!(file(20), Settings::None);
    let general = w.write("MangoHud.conf", "fps\n");
    assert_eq!(file(20), Settings::File(general.clone()));
    let own = w.write("game.conf", "fps\n");
    assert_eq!(file(20), Settings::File(own));

    // a Windows game goes by the name of its program
    w.process(21, wine, &[ON], &[HUD]);
    let d = w.proc().join("21");
    std::fs::write(d.join("comm"), "Gears5.exe\n").unwrap();
    assert_eq!(file(21), Settings::File(general.clone()));
    let gears = w.write("wine-Gears5.conf", "fps\n");
    assert_eq!(file(21), Settings::File(gears));
    // a name longer than the kernel keeps comes from the command line
    std::fs::write(d.join("comm"), "HorizonForbidde\n").unwrap();
    std::fs::write(d.join("cmdline"), "Z:\\games\\Horizon.Forbidden.exe\0-x\0").unwrap();
    let horizon = w.write("wine-Horizon.Forbidden.conf", "fps\n");
    assert_eq!(file(21), Settings::File(horizon));

    // named by the launch
    let named = w.write("mine.conf", "fps\n");
    let n = named.to_string_lossy().into_owned();
    w.process(
        22,
        "/usr/bin/game",
        &[ON, ("MANGOHUD_CONFIGFILE", &n)],
        &[HUD],
    );
    assert_eq!(file(22), Settings::File(named));
    let from_cwd = ("MANGOHUD_CONFIGFILE", ".config/MangoHud/mine.conf");
    w.process(22, "/usr/bin/game", &[ON, from_cwd], &[HUD]);
    assert_eq!(
        file(22),
        Settings::File(w.home().join(".config/MangoHud/mine.conf"))
    );
    w.process(
        22,
        "/usr/bin/game",
        &[ON, ("MANGOHUD_CONFIGFILE", "/nowhere.conf")],
        &[HUD],
    );
    assert_eq!(file(22), Settings::None);

    // another place for the settings of programs (Steam as a Flatpak)
    let other = w.dir.path().join("flat");
    std::fs::create_dir_all(other.join("MangoHud")).unwrap();
    std::fs::write(other.join("MangoHud/MangoHud.conf"), "").unwrap();
    let o = other.to_string_lossy().into_owned();
    w.process(23, "/usr/bin/other", &[ON, ("XDG_CONFIG_HOME", &o)], &[HUD]);
    assert_eq!(
        file(23),
        Settings::File(other.join("MangoHud/MangoHud.conf"))
    );
}

#[test]
fn a_game_that_cannot_be_switched_says_why() {
    let w = World::new();
    w.process(30, "/usr/bin/game", &[ON], &[HUD]);
    assert_eq!(w.look(&[30]), Hud::Fixed(Why::NoFile));
    assert!(w.show(&[30], false).is_err());
    let f = w.write("MangoHud.conf", "fps\n");
    assert_eq!(w.look(&[30]), Hud::Shown(true));
    for (config, is) in [
        ("fps,gpu_stats", Hud::Fixed(Why::AtLaunch)),
        ("", Hud::Fixed(Why::AtLaunch)),
        ("read_cfg=0,fps", Hud::Fixed(Why::AtLaunch)),
        ("read_cfg,no_display", Hud::Fixed(Why::AtLaunch)),
        ("read_cfg,fps", Hud::Shown(true)),
    ] {
        w.process(
            30,
            "/usr/bin/game",
            &[ON, ("MANGOHUD_CONFIG", config)],
            &[HUD],
        );
        assert_eq!(w.look(&[30]), is, "{config}");
    }
    assert_eq!(text(&f), "fps\n");
    assert!(!w.state().exists(), "looking writes nothing");
}

/// 2026-12-29: MangoHud 0.8.4 crashed Cyberpunk 2077 when its settings changed.
#[test]
fn a_mangohud_that_cannot_take_a_change_is_left_alone() {
    const GL: &str = "/usr/lib/mangohud/libMangoHud_opengl.so";
    let w = World::new();
    let f = w.write("MangoHud.conf", "fps\n");
    let left_alone = |pid: u32, why: &str| {
        assert_eq!(w.look(&[pid]), Hud::Fixed(Why::Unsafe), "{why}");
        assert!(w.show(&[pid], false).is_err(), "{why}");
        assert_eq!(text(&f), "fps\n", "{why}");
        assert!(!w.state().exists(), "{why}");
    };
    w.process(35, "/usr/bin/game", &[ON], &[HUD]);
    w.library(35, HUD, "");
    left_alone(35, "it says nothing");
    w.process(36, "/usr/bin/game", &[ON], &[HUD, GL]);
    w.library(36, GL, "");
    left_alone(36, "one of two says nothing");
    w.process(37, "/usr/bin/game", &[ON], &[HUD]);
    std::fs::remove_dir_all(w.proc().join("37/root")).unwrap();
    left_alone(37, "it cannot be read");
    // updated while the game runs: the new file is there, the old one runs
    let gone = format!("{HUD} (deleted)");
    w.process(38, "/usr/bin/game", &[ON], &[gone.as_str()]);
    w.library(38, HUD, "\0mangohud-reload-safe=1\0");
    left_alone(38, "another one runs");
    // the same place, another file: it is looked at again
    w.library(35, HUD, "\0mangohud-reload-safe=1\0");
    assert_eq!(w.look(&[35]), Hud::Shown(true));
    w.show(&[35], false).unwrap();
    assert_eq!(w.look(&[35]), Hud::Shown(false));
}

#[test]
fn it_is_switched_while_the_game_runs_and_taken_out_after_it() {
    let w = World::new();
    // hidden from the start, as in the user's own file
    let own = "fps\nno_display #custom_command\ngpu_stats\n";
    let f = w.write("MangoHud.conf", own);
    // a launcher beside the game: the larger one is the game
    w.process(40, "/usr/bin/launcher", &[ON], &[HUD]);
    w.process(41, "/usr/bin/game", &[ON], &[HUD]);
    assert_eq!(w.look(&[40, 41]), Hud::Shown(false));
    assert_eq!(w.tidy(), 0);
    assert!(!w.state().exists(), "nothing was switched: nothing is made");

    w.show(&[40, 41], true).unwrap();
    assert_eq!(text(&f), format!("{own}no_display=0 {MARK}\n"));
    assert_eq!(w.look(&[40, 41]), Hud::Shown(true));
    w.show(&[40, 41], true).unwrap();
    assert_eq!(text(&f).matches(MARK).count(), 1);
    // hidden again is what the file says by itself
    w.show(&[40, 41], false).unwrap();
    assert_eq!(text(&f), own);
    w.show(&[40, 41], true).unwrap();

    // it runs on: the line stays, whoever asks
    assert_eq!(w.tidy(), 1);
    assert_eq!(w.look(&[40, 41]), Hud::Shown(true));
    w.ends(41);
    assert_eq!(w.tidy(), 0);
    assert_eq!(text(&f), own);
    assert_eq!(text(&w.state().join(RECORD)), "");
}

#[test]
fn a_line_that_was_left_behind_goes_at_the_next_start() {
    let w = World::new();
    let f = w.write("MangoHud.conf", "fps");
    w.process(50, "/usr/bin/game", &[ON], &[HUD]);
    w.show(&[50], false).unwrap();
    assert_eq!(text(&f), format!("fps\nno_display=1 {MARK}"));
    // the computer went off; the number belongs to another program now
    w.stat(50, 'S', 9000);
    assert_eq!(w.tidy(), 0);
    assert_eq!(text(&f), "fps");
    // a process that has ended and is only waited for has ended
    w.stat(50, 'S', 500);
    w.show(&[50], false).unwrap();
    w.stat(50, 'Z', 500);
    assert_eq!(w.tidy(), 0);
    assert_eq!(text(&f), "fps");
    // the file is gone: nothing to take out, and it is not asked for again
    w.stat(50, 'S', 500);
    w.show(&[50], false).unwrap();
    std::fs::remove_file(&f).unwrap();
    w.ends(50);
    assert_eq!(w.tidy(), 0);
    assert_eq!(text(&w.state().join(RECORD)), "");
}

#[test]
fn two_games_with_one_file_keep_the_line_until_both_have_ended() {
    let w = World::new();
    let f = w.write("MangoHud.conf", "fps\n");
    w.process(60, "/usr/bin/one", &[ON], &[HUD]);
    w.process(61, "/usr/bin/two", &[ON], &[HUD]);
    w.show(&[60], false).unwrap();
    w.show(&[61], true).unwrap();
    w.show(&[61], false).unwrap();
    w.ends(60);
    assert_eq!(w.tidy(), 1);
    assert_eq!(w.look(&[61]), Hud::Shown(false));
    w.ends(61);
    assert_eq!(w.tidy(), 0);
    assert_eq!(text(&f), "fps\n");
}

#[test]
fn a_link_stays_a_link_and_the_rights_stay() {
    use std::os::unix::fs::PermissionsExt;
    let w = World::new();
    let real = w.dir.path().join("dotfiles.conf");
    std::fs::write(&real, "fps\n").unwrap();
    std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600)).unwrap();
    let link = w.config("MangoHud.conf");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    w.process(70, "/usr/bin/game", &[ON], &[HUD]);
    w.show(&[70], false).unwrap();
    assert!(link.is_symlink());
    assert!(text(&real).contains(MARK));
    w.ends(70);
    assert_eq!(w.tidy(), 0);
    assert_eq!(text(&real), "fps\n");
    assert_eq!(
        std::fs::metadata(&real).unwrap().permissions().mode() & 0o777,
        0o600
    );
}

#[test]
fn a_file_that_cannot_be_written_is_left_alone() {
    use std::os::unix::fs::PermissionsExt;
    if nix::unistd::getuid().is_root() {
        return;
    }
    let w = World::new();
    let f = w.write("MangoHud.conf", "fps\n");
    std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o400)).unwrap();
    w.process(80, "/usr/bin/game", &[ON], &[HUD]);
    assert_eq!(w.look(&[80]), Hud::Fixed(Why::Locked));
    assert!(w.show(&[80], false).is_err());
    assert_eq!(text(&f), "fps\n");
}
