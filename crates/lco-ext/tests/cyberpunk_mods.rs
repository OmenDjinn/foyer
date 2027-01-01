//! `extensions/cyberpunk-mods` through the real host and its sandbox, with the real mod engine, on a made-up game: what
//! `extensions/tests/cyberpunk-mods/run.py` checks in depth, once with the console's own plan of folders. It is alone in
//! this file because it sets `HOME`. Without the engine on this computer it is skipped: the engine is not part of the
//! repository (`scripts/cyberpunk-mods.sh` links it).

mod common;
use common::*;
use lco_ext::host::ModFile;
use lco_ext::registry::GameRef;
use std::path::{Path, PathBuf};

const ID: &str = "app.lutrisconsole.cyberpunk-mods";

fn third(var: &str, default: &str) -> Option<PathBuf> {
    let p = std::env::var_os(var)
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..").join(default));
    p.is_dir().then_some(p)
}

#[test]
fn a_mod_goes_in_moves_and_comes_out_through_the_real_sandbox() {
    let (Some(engine), Some(runtime)) = (
        third("LCO_AMETHYST_DIR", "amethyst-mod-manager/2.6.6/AppDir"),
        third("LCO_MSVC_RUNTIME", "framewarp-kit/msvc-runtime-14.52"),
    ) else {
        eprintln!("SKIPPED: the mod engine is not on this computer");
        return;
    };
    let t = tempfile::Builder::new()
        .prefix("lco-cp-")
        .tempdir_in(scratch())
        .unwrap();
    let top = t.path().canonicalize().unwrap();
    // the links of scripts/cyberpunk-mods.sh, in a home of the test's own
    let lib = top.join("home/.local/lib/lutris-console");
    std::fs::create_dir_all(&lib).unwrap();
    std::os::unix::fs::symlink(engine, lib.join("amethyst")).unwrap();
    std::os::unix::fs::symlink(runtime, lib.join("msvc-runtime")).unwrap();
    // SAFETY: the only test of this binary, and no thread of the host runs yet
    unsafe { std::env::set_var("HOME", top.join("home")) };

    let apps = top.join("Steam/steamapps");
    let put = |rel: &str, text: &str| {
        let p = apps.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    };
    put("common/Cyberpunk 2077/bin/x64/Cyberpunk2077.exe", "MZ exe");
    put("common/Cyberpunk 2077/bin/x64/d3d12.dll", "theirs");
    put(
        "common/Cyberpunk 2077/archive/pc/content/basegame_1.archive",
        "vanilla",
    );
    put(
        "compatdata/1091500/pfx/user.reg",
        "WINE REGISTRY Version 2\n",
    );
    put(
        "compatdata/1091500/pfx/system.reg",
        "WINE REGISTRY Version 2\n",
    );
    put(
        "libraryfolders.vdf",
        &format!(
            "\"libraryfolders\"\n{{\n\t\"0\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t}}\n}}\n",
            top.join("Steam").display()
        ),
    );
    put(
        "appmanifest_1091500.acf",
        "\"AppState\"\n{\n\t\"appid\"\t\t\"1091500\"\n\t\"StateFlags\"\t\t\"4\"\n\t\"installdir\"\t\t\"Cyberpunk 2077\"\n\t\"buildid\"\t\t\"77\"\n}\n",
    );
    let steam = top.join("Steam").to_string_lossy().into_owned();
    let e = env_with(move |c| {
        c.known_paths.insert("steam_root".into(), vec![steam]);
        // the console's own time limits: the engine really works here
        c.policy = lco_ext::host::Policy::default();
    });
    // where scripts/cyberpunk-mods.sh puts it: among the user's own extensions, in a folder named by the id
    let to = e.paths.user.join(ID);
    std::fs::create_dir_all(&to).unwrap();
    for f in std::fs::read_dir(repo_root().join("extensions/cyberpunk-mods")).unwrap() {
        let f = f.unwrap();
        if f.file_type().unwrap().is_file() {
            std::fs::copy(f.path(), to.join(f.file_name())).unwrap();
        }
    }
    e.host.rescan();
    e.host.grant_consent(ID).expect("consent");
    e.host.enable(ID).expect("enable");

    let mut g: GameRef = game("Cyberpunk 2077");
    g.ids.insert("steam_appid".into(), "1091500".into());
    assert_eq!(e.host.mods_manager(&g).as_deref(), Some(ID));
    // the library knows no folder of a Steam game: the button on its page must be there all the same
    assert_eq!(g.dir, None);
    let slot = |g: &GameRef| {
        e.host.forget_game(ID, &g.key);
        e.host.mods_summary(ID, g, true).expect("the slot").0
    };
    assert_eq!(slot(&g)["state"], "ready", "{}", slot(&g));
    let l = e.host.mods_list(ID, &g).expect("the empty list");
    assert!(l.rows.is_empty() && l.can_change, "{l:?}");

    let mods = e.host.mods_dir(&g).unwrap();
    assert_eq!(mods, apps.join("common/Cyberpunk 2077 Mods"));
    std::fs::create_dir_all(mods.join("Downloads")).unwrap();
    let inside = apps.join("common/Cyberpunk 2077/archive/pc/mod/look.archive");
    for (name, text) in [("One", "one"), ("Two", "two")] {
        let path = mods.join(format!("Downloads/{name}.zip"));
        zip_with(&path, &[("archive/pc/mod/look.archive", text.as_bytes())]);
        let f = ModFile {
            path,
            name: name.into(),
            version: "1".into(),
            mod_id: 0,
            file_id: 0,
        };
        e.host.mods_install(ID, &g, &f, None).expect("install");
        assert_eq!(std::fs::read_to_string(&inside).unwrap(), text);
    }
    let ids = || -> Vec<String> {
        let l = e.host.mods_list(ID, &g).unwrap();
        l.rows.into_iter().map(|r| r.id).collect()
    };
    assert_eq!(ids(), ["Two", "One"]);
    assert_eq!(slot(&g)["text"], "2 mods", "{}", slot(&g));
    e.host
        .mods_act(ID, &g, "move", "One", Some(1), None)
        .expect("move");
    assert_eq!(ids(), ["One", "Two"]);
    assert_eq!(std::fs::read_to_string(&inside).unwrap(), "one");
    for id in ["One", "Two"] {
        e.host
            .mods_act(ID, &g, "remove", id, None, None)
            .expect("remove");
    }
    assert!(ids().is_empty());
    assert!(!inside.exists());
    assert_eq!(
        std::fs::read_to_string(apps.join("common/Cyberpunk 2077/bin/x64/d3d12.dll")).unwrap(),
        "theirs"
    );
}
