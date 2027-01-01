use super::*;
use std::os::unix::fs::PermissionsExt;

#[test]
fn keys_and_ids() {
    assert_eq!(key("youtube"), "app:youtube");
    assert_eq!(id_of("app:youtube"), Some("youtube"));
    assert_eq!(id_of("app:"), None);
    assert_eq!(id_of("42"), None);
    assert!(is_key("app:other") && !is_key("steam:1"));
    assert_eq!(by_key("app:youtube").map(|a| a.label), Some("YouTube"));
    assert_eq!(by_key("app:nope"), None);
    assert_eq!(class("youtube"), "lco-app-youtube");
    // ids are unique and fit `[a-z0-9-]+`
    for (i, a) in APPS.iter().enumerate() {
        assert!(!a.id.is_empty());
        assert!(
            a.id.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        );
        assert!(APPS[..i].iter().all(|b| b.id != a.id));
    }
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

#[test]
fn the_main_process_is_told_by_its_class() {
    let main = s(&[
        "/opt/brave-origin-bin/brave",
        "--kiosk",
        "--class=lco-app-youtube",
        "https://x",
    ]);
    assert_eq!(main_of(&main), Some("youtube"));
    let renderer = s(&[
        "/opt/brave-origin-bin/brave",
        "--type=renderer",
        "--class=lco-app-youtube",
    ]);
    assert_eq!(main_of(&renderer), None);
    assert_eq!(main_of(&s(&["brave", "--class=brave-origin"])), None);
    assert_eq!(main_of(&s(&["brave", "--class=lco-app-"])), None);
    assert_eq!(main_of(&s(&["brave"])), None);
}

#[test]
fn a_rewritten_process_title_is_read_too() {
    // what /proc/<pid>/cmdline of a running Brave 159 holds: one string, no NUL between arguments
    let main = s(&[
        "/opt/brave-origin-bin/brave --kiosk --class=lco-app-youtube --user-agent=Mozilla/5.0 (PS4; Leanback Shell) https://www.youtube.com/tv",
    ]);
    assert_eq!(main_of(&main), Some("youtube"));
    let renderer =
        s(&["/opt/brave-origin-bin/brave --type=renderer --class=lco-app-youtube --lang=en-US"]);
    assert_eq!(main_of(&renderer), None);
    assert_eq!(
        main_of(&s(&["/opt/brave-origin-bin/brave --kiosk https://x"])),
        None
    );
}

#[test]
fn argv_carries_kiosk_class_agent_profile_and_url() {
    let yt = find("youtube").unwrap();
    let a: Vec<String> = argv(&Set::built_in(), yt, Path::new("/p/prof"), None, true)
        .into_iter()
        .map(|o| o.into_string().unwrap())
        .collect();
    for want in [
        "--kiosk",
        "--class=lco-app-youtube",
        "--ozone-platform=wayland",
        "--user-data-dir=/p/prof",
        "--no-first-run",
        "--password-store=basic",
    ] {
        assert!(a.iter().any(|x| x == want), "{want} in {a:?}");
    }
    assert_eq!(
        a.last().map(String::as_str),
        Some("https://www.youtube.com/tv")
    );
    assert!(
        a.iter()
            .any(|x| x.starts_with("--user-agent=") && x.contains("Leanback"))
    );
    // what the tracker reads back
    assert_eq!(main_of(&a), Some("youtube"));
    // no automation switches: YouTube's sign-in check must see a normal browser
    assert!(
        !a.iter()
            .any(|x| x.contains("AutomationControlled") || x.contains("remote-debugging"))
    );
    let x11: Vec<OsString> = argv(&Set::built_in(), yt, Path::new("/p"), None, false);
    assert!(!x11.iter().any(|x| x == "--ozone-platform=wayland"));
    // YouTube has no helper: nothing is loaded into it
    assert!(!yt.helper);
    assert!(!a.iter().any(|x| x.starts_with("--load-extension")));
}

#[test]
fn the_web_browser_loads_the_helper_and_keeps_its_own_agent() {
    let web = find("browser").unwrap();
    assert!(web.helper);
    assert_eq!(by_key("app:browser"), Some(web));
    let a: Vec<String> = argv(
        &Set::built_in(),
        web,
        Path::new("/p/prof"),
        Some(Path::new("/p/ext")),
        true,
    )
    .into_iter()
    .map(|o| o.into_string().unwrap())
    .collect();
    assert!(a.iter().any(|x| x == "--load-extension=/p/ext"), "{a:?}");
    assert!(a.iter().any(|x| x == "--kiosk"));
    assert!(!a.iter().any(|x| x.starts_with("--user-agent=")));
    assert_eq!(
        a.last().map(String::as_str),
        Some("https://search.brave.com/")
    );
    assert_eq!(main_of(&a), Some("browser"));
    // the extension uses no debugger bar and the browser no automation switches
    assert!(
        !a.iter()
            .any(|x| x.contains("AutomationControlled") || x.contains("remote-debugging"))
    );
    // its id is the one the native host trusts its callers by
    assert_eq!(web.id, crate::browser::link::APP_ID);
}

/// KDE's Plasma Browser Integration.
const PLASMA_INTEGRATION_ID: &str = "cimiefiiaegbelhefglklhhakcgmhkai";

fn exe(dir: &Path, name: &str) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let p = dir.join(name);
    std::fs::write(&p, "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p
}

#[test]
fn the_browser_is_found_on_path_then_in_opt() {
    let t = tempfile::tempdir().unwrap();
    let bin = t.path().join("bin");
    let opt = t.path().join("opt");
    let fallback = opt.join("brave-origin").to_string_lossy().into_owned();
    let mut sheet = Set::built_in().sheet.clone();
    sheet.places = vec![fallback.clone()];
    assert_eq!(browser_with(&sheet, bin.as_os_str()), None);
    exe(&opt, "brave-origin");
    assert_eq!(
        browser_with(&sheet, bin.as_os_str()),
        Some(PathBuf::from(&fallback))
    );
    let on_path = exe(&bin, "brave-origin-stable");
    assert_eq!(browser_with(&sheet, bin.as_os_str()), Some(on_path));
    // a file that cannot run does not count
    std::fs::write(bin.join("brave-origin"), "").unwrap();
    assert_eq!(
        browser_with(&sheet, bin.as_os_str()),
        Some(bin.join("brave-origin-stable"))
    );
    // the regular Brave is no browser for the apps
    let old = t.path().join("old");
    exe(&old, "brave");
    exe(&old, "brave-browser");
    sheet.places.clear();
    assert_eq!(browser_with(&sheet, old.as_os_str()), None);
}

fn read(p: &Path) -> serde_json::Value {
    serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap()
}

#[test]
fn seeding_a_new_profile() {
    let t = tempfile::tempdir().unwrap();
    let prof = t.path().join("apps/youtube/profile");
    seed_profile(
        &Set::built_in(),
        &prof,
        Some(Path::new("/home/u/Downloads")),
    )
    .unwrap();
    let p = read(&prof.join("Default/Preferences"));
    assert_eq!(p["credentials_enable_service"], false);
    assert_eq!(p["translate"]["enabled"], false);
    assert_eq!(p["profile"]["exit_type"], "Normal");
    assert_eq!(
        p["profile"]["default_content_setting_values"]["notifications"],
        2
    );
    assert_eq!(p["download"]["default_directory"], "/home/u/Downloads");
    assert_eq!(
        p["download"]["prompt_for_download"], false,
        "no file dialog"
    );
    assert_eq!(
        p["extensions"]["external_uninstalls"],
        serde_json::json!([PLASMA_INTEGRATION_ID])
    );
    let state = read(&prof.join("Local State"));
    assert_eq!(state["brave"]["p3a"]["enabled"], false);
    // without it Brave Origin opens its first screen and no page
    assert_eq!(state["brave"]["origin"]["free_tier_accepted"], true);
    assert!(state["brave"]["origin"].get("purchase_validated").is_none());
}

#[test]
fn seeding_keeps_what_the_browser_wrote() {
    let t = tempfile::tempdir().unwrap();
    let prof = t.path().join("profile");
    std::fs::create_dir_all(prof.join("Default")).unwrap();
    std::fs::write(
        prof.join("Default/Preferences"),
        r#"{"profile":{"exit_type":"Crashed","name":"Person 1"},"extensions":{"external_uninstalls":["other"]},"zoom":1}"#,
    )
    .unwrap();
    std::fs::write(prof.join("Local State"), "not json").unwrap();
    seed_profile(&Set::built_in(), &prof, None).unwrap();
    let p = read(&prof.join("Default/Preferences"));
    assert_eq!(p["profile"]["exit_type"], "Normal", "a stop is not a crash");
    assert_eq!(p["profile"]["name"], "Person 1");
    assert_eq!(p["zoom"], 1);
    assert_eq!(
        p["download"]["prompt_for_download"], false,
        "with no Downloads folder too"
    );
    assert!(p["download"].get("default_directory").is_none());
    assert_eq!(
        p["extensions"]["external_uninstalls"],
        serde_json::json!(["other", PLASMA_INTEGRATION_ID])
    );
    assert_eq!(
        read(&prof.join("Local State"))["brave"]["p3a"]["enabled"],
        false
    );
    assert_eq!(
        std::fs::read_to_string(prof.join("Local State.broken")).unwrap(),
        "not json"
    );
    // a second seed changes nothing
    let before = std::fs::read(prof.join("Default/Preferences")).unwrap();
    seed_profile(&Set::built_in(), &prof, None).unwrap();
    assert_eq!(
        std::fs::read(prof.join("Default/Preferences")).unwrap(),
        before
    );
    assert!(!prof.join("Default/Preferences.lco-tmp").exists());
}
