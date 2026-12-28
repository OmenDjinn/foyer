use super::*;

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("lco-lutris-env-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("runners")).unwrap();
    std::fs::create_dir_all(d.join("games")).unwrap();
    d
}

#[test]
fn a_later_level_wins_an_empty_value_included() {
    let d = tmp("levels");
    std::fs::write(
        d.join("system.yml"),
        "system:\n  env:\n    A: sys\n    B: sys\n    C: sys\n",
    )
    .unwrap();
    std::fs::write(
        d.join("runners/steam.yml"),
        "steam: {}\nsystem:\n  env:\n    B: runner\n    C: ''\n    N: 5\n    T: true\n    F: false\n    Z:\n",
    )
    .unwrap();
    std::fs::write(
        d.join("games/steam-7-1.yml"),
        "game:\n  appid: '7'\nsystem:\n  env:\n    C: game\n",
    )
    .unwrap();
    let e = merged_env(&[&d], "steam", "steam-7-1");
    assert_eq!(e["A"], "sys");
    assert_eq!(e["B"], "runner");
    assert_eq!(e["C"], "game");
    assert_eq!(e["N"], "5");
    assert_eq!(e["T"], "True");
    assert_eq!(e["F"], "False");
    assert!(
        !e.contains_key("Z"),
        "a key with no value is left out, as Lutris leaves it out"
    );
    // without the game level the runner's empty value stands
    assert_eq!(merged_env(&[&d], "steam", "")["C"], "");
    // no runner, no game: the system level alone
    assert_eq!(merged_env(&[&d], "", "")["B"], "sys");
}

#[test]
fn the_first_folder_wins_and_one_folder_alone_reads_nothing_from_the_other() {
    let config = tmp("config");
    let data = tmp("data");
    std::fs::write(
        config.join("system.yml"),
        "system:\n  env:\n    A: config\n",
    )
    .unwrap();
    std::fs::write(
        data.join("system.yml"),
        "system:\n  env:\n    A: data\n    B: data\n",
    )
    .unwrap();
    std::fs::write(
        data.join("runners/steam.yml"),
        "system:\n  env:\n    R: data\n",
    )
    .unwrap();
    let e = merged_env(&[&config, &data], "steam", "");
    // one file per level: the config folder's system.yml hides the data folder's whole file
    assert_eq!(e["A"], "config");
    assert!(!e.contains_key("B"));
    // with several folders given, a level the first lacks comes from the next (callers pass one folder)
    assert_eq!(e["R"], "data");
    // the one-folder rule: given only the config folder, nothing comes from the data folder
    let one = merged_env(&[&config], "steam", "");
    assert_eq!(one["A"], "config");
    assert!(!one.contains_key("R"));
}

#[test]
fn a_steam_games_appid_is_read_as_text_or_number() {
    let d = tmp("appid");
    std::fs::write(d.join("games/a.yml"), "game:\n  appid: '1091500'\n").unwrap();
    std::fs::write(d.join("games/b.yml"), "game:\n  appid: 730\n").unwrap();
    std::fs::write(d.join("games/c.yml"), "game:\n  exe: x.exe\n").unwrap();
    std::fs::write(d.join("games/d.yml"), "game:\n  appid: ''\n").unwrap();
    assert_eq!(
        game_appid(&d.join("games/a.yml")).as_deref(),
        Some("1091500")
    );
    assert_eq!(game_appid(&d.join("games/b.yml")).as_deref(), Some("730"));
    assert_eq!(game_appid(&d.join("games/c.yml")), None);
    assert_eq!(game_appid(&d.join("games/d.yml")), None);
    assert_eq!(game_appid(&d.join("games/none.yml")), None);
}

#[test]
fn names_and_values_no_environment_can_hold_are_left_out() {
    let d = tmp("badnames");
    std::fs::write(
        d.join("system.yml"),
        "system:\n  env:\n    '': x\n    A=B: y\n    \"N\\0UL\": z\n    V: \"a\\0b\"\n    OK: '1'\n    T: true\n",
    )
    .unwrap();
    let env = merged_env(&[&d], "", "");
    assert_eq!(
        env.into_iter().collect::<Vec<_>>(),
        vec![
            ("OK".to_string(), "1".to_string()),
            ("T".to_string(), "True".to_string())
        ]
    );
}

#[test]
fn a_broken_file_gives_no_env() {
    let d = tmp("broken");
    std::fs::write(d.join("system.yml"), "system: [unclosed\n").unwrap();
    assert!(merged_env(&[&d], "", "").is_empty());
}

#[test]
fn a_key_that_is_not_a_string_is_left_out_as_lutris_leaves_it_out() {
    let d = tmp("keys");
    std::fs::write(
        d.join("system.yml"),
        "system:\n  env:\n    1: a\n    true: b\n    OK: c\n",
    )
    .unwrap();
    let env = merged_env(&[&d], "", "");
    assert_eq!(
        env.into_iter().collect::<Vec<_>>(),
        vec![("OK".to_string(), "c".to_string())]
    );
}

#[test]
fn a_game_runs_without_steam_only_with_the_flag_and_a_binary() {
    let d = tmp("nosteam");
    let w = |n: &str, t: &str| {
        let p = d.join(format!("games/{n}.yml"));
        std::fs::write(&p, t).unwrap();
        p
    };
    assert!(runs_without_steam(&w(
        "a",
        "game:\n  run_without_steam: true\n  steamless_binary: /x/game\n"
    )));
    // the flag alone, or an empty binary, starts Steam as usual
    assert!(!runs_without_steam(&w(
        "b",
        "game:\n  run_without_steam: true\n"
    )));
    assert!(!runs_without_steam(&w(
        "c",
        "game:\n  run_without_steam: true\n  steamless_binary: ''\n"
    )));
    assert!(!runs_without_steam(&w(
        "d",
        "game:\n  run_without_steam: false\n  steamless_binary: /x/game\n"
    )));
    assert!(!runs_without_steam(&w(
        "e",
        "game:\n  steamless_binary: /x/game\n"
    )));
    // only the game: section counts
    assert!(!runs_without_steam(&w(
        "f",
        "steam:\n  run_without_steam: true\n  steamless_binary: /x/game\n"
    )));
    assert!(!runs_without_steam(&w("g", "game: [unclosed\n")));
    assert!(!runs_without_steam(&d.join("games/none.yml")));
}
