use super::*;
use std::path::PathBuf;

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("lco-pm-env-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn map(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

#[test]
fn env_merges_system_runner_game() {
    let d = tmp("merge");
    std::fs::create_dir_all(d.join("runners")).unwrap();
    std::fs::create_dir_all(d.join("games")).unwrap();
    std::fs::write(
        d.join("system.yml"),
        "system:\n  env:\n    A: sys\n    B: sys\n    C: sys\n    PRESENTMON_LAYER: '1'\n",
    )
    .unwrap();
    std::fs::write(
        d.join("runners/wine.yml"),
        "system:\n  env:\n    B: runner\n    C: ''\n    D: 5\n",
    )
    .unwrap();
    std::fs::write(
        d.join("games/g-1.yml"),
        "system:\n  env:\n    C: game\n    E: true\n    PRESENTMON_LAYER: ''\n",
    )
    .unwrap();
    let e = merged_env_in(&d.join("no-config"), &d, "wine", "g-1");
    assert_eq!(e["A"], "sys");
    assert_eq!(e["B"], "runner"); // the runner wins over the system
    assert_eq!(e["C"], "game"); // the game wins; an empty value at the runner did not erase "sys" first
    assert_eq!(e["D"], "5");
    assert_eq!(e["E"], "True");
    assert_eq!(
        e["PRESENTMON_LAYER"], "",
        "an empty value overrides, as in Lutris"
    );
    assert!(!wanted(&e).layer);
    // without the game level
    let e2 = merged_env_in(&d.join("no-config"), &d, "wine", "");
    assert_eq!(
        e2["C"], "",
        "empty at the runner overrides the system value"
    );
    // missing files and an unknown runner are just empty layers
    let none = d.join("no-config");
    assert!(merged_env_in(&none, &d, "nope", "nope").contains_key("A"));
    assert!(!merged_env_in(&none, &d.join("none"), "wine", "g").contains_key("A"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn wanted_reads_the_switches() {
    let w = wanted(&map(&[]));
    assert_eq!(w, Wanted::default());
    let w = wanted(&map(&[("PRESENTMON_LAYER", "1")]));
    assert!(w.layer && w.record && w.limit_text.is_empty());
    let w = wanted(&map(&[
        ("PRESENTMON_LAYER", "1"),
        ("LCO_PRESENTMON_RECORD", "0"),
        ("PRESENTMON_FPS_CAP", "60"),
    ]));
    assert!(w.layer && !w.record);
    assert_eq!(w.limit_text, "60 fps");
    // only exactly "1" loads the layer
    for v in ["true", "yes", "2", "", " 1", "01"] {
        let w = wanted(&map(&[("PRESENTMON_LAYER", v)]));
        assert!(!w.layer && !w.record, "{v:?}");
    }
    assert!(
        wanted(&map(&[
            ("PRESENTMON_LAYER", "1"),
            ("LCO_PRESENTMON_RECORD", "1")
        ]))
        .record
    );
}

#[test]
fn wanted_limit_text_uses_the_layers_variables() {
    let w = wanted(&map(&[
        ("PRESENTMON_LAYER", "1"),
        ("PRESENTMON_FPS_CAP", "141"),
        ("PRESENTMON_CAP_PLACEMENT", "front"),
    ]));
    assert_eq!(w.limit_text, "141 fps, front edge");
    let t = |cap: &str, place: &str| {
        let mut p = vec![("PRESENTMON_LAYER", "1"), ("PRESENTMON_FPS_CAP", cap)];
        if !place.is_empty() {
            p.push(("PRESENTMON_CAP_PLACEMENT", place));
        }
        wanted(&map(&p)).limit_text
    };
    assert_eq!(t("auto", ""), "Auto");
    assert_eq!(t("AUTO", "back"), "Auto, back edge");
    assert_eq!(t("off", "front"), "");
    assert_eq!(t("", ""), "");
    assert_eq!(t("60", ""), "60 fps");
    assert_eq!(t("60", "async"), "60 fps");
    assert_eq!(t("60", "late"), "60 fps");
    assert_eq!(t("60", "early"), "60 fps, front edge");
    assert_eq!(t("60", "predictive"), "60 fps, predictive");
    assert_eq!(t("0", ""), "");
    assert_eq!(t("10001", ""), "");
    assert_eq!(t("fast", ""), "");
    // the old, wrong name is not read
    assert_eq!(
        wanted(&map(&[
            ("PRESENTMON_LAYER", "1"),
            ("PRESENTMON_FPS_LIMIT", "60")
        ]))
        .limit_text,
        ""
    );
    // the layer's kill switch
    let w = wanted(&map(&[
        ("PRESENTMON_LAYER", "1"),
        ("DISABLE_PRESENTMON_LAYER", "1"),
    ]));
    assert!(!w.layer && !w.record);
}

#[test]
fn empty_game_value_switches_the_global_off() {
    let d = tmp("emptyover");
    std::fs::create_dir_all(d.join("games")).unwrap();
    std::fs::write(
        d.join("system.yml"),
        "system:\n  env:\n    PRESENTMON_LAYER: '1'\n    PRESENTMON_FPS_CAP: '60'\n",
    )
    .unwrap();
    std::fs::write(
        d.join("games/a.yml"),
        "system:\n  env:\n    PRESENTMON_LAYER: ''\n",
    )
    .unwrap();
    std::fs::write(
        d.join("games/b.yml"),
        "system:\n  env:\n    PRESENTMON_FPS_CAP: ''\n",
    )
    .unwrap();
    let a = merged_env_in(&d.join("no-config"), &d, "", "a");
    let w = wanted(&a);
    assert!(!w.layer && !w.record, "layer off");
    let b = merged_env_in(&d.join("no-config"), &d, "", "b");
    let w = wanted(&b);
    assert!(w.layer && w.limit_text.is_empty(), "no cap");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn one_folder_is_read_the_config_folder_when_it_exists_else_the_data_folder() {
    let config = tmp("one-config");
    let data = tmp("one-data");
    std::fs::create_dir_all(data.join("runners")).unwrap();
    std::fs::write(data.join("system.yml"), "system:\n  env:\n    A: data\n").unwrap();
    std::fs::write(
        data.join("runners/wine.yml"),
        "system:\n  env:\n    R: data\n",
    )
    .unwrap();
    std::fs::write(
        config.join("system.yml"),
        "system:\n  env:\n    A: config\n",
    )
    .unwrap();
    // the config folder exists: nothing at all comes from the data folder, as in Lutris
    let e = merged_env_in(&config, &data, "wine", "");
    assert_eq!(e["A"], "config");
    assert!(!e.contains_key("R"));
    // no config folder: the data folder
    let e = merged_env_in(&data.join("missing"), &data, "wine", "");
    assert_eq!(e["A"], "data");
    assert_eq!(e["R"], "data");
    let _ = std::fs::remove_dir_all(&config);
    let _ = std::fs::remove_dir_all(&data);
}
