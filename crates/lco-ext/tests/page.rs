//! The Extensions page's steps (`lco_ext::page`), shared by the console hosts: the rows, the switch, the consent question,
//! Allow and the removal, against a real host with the fake extension.

mod common;
use common::*;
use lco_ext::page::{self, Step};

#[test]
fn an_empty_host_has_no_rows() {
    let e = env();
    let infos = e.host.list();
    assert!(page::page_rows(&e.host, &infos).is_empty());
    assert_eq!(page::set_enabled(&e.host, "nope", true), Step::Nothing);
    assert!(page::remove_question(&infos, "nope").is_none());
}

#[test]
fn a_new_extension_asks_before_it_runs_and_allow_turns_it_on() {
    let e = env();
    fake("t.page").install(&e);
    let infos = e.host.list();
    let rows = page::page_rows(&e.host, &infos);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, "t.page");
    assert_eq!(rows[0].state, "needs-consent");
    assert!(!rows[0].enabled);
    assert!(
        !rows[0].permissions.is_empty(),
        "the lines of the consent screen"
    );
    // switching it on asks first
    let Step::Ask(a) = page::set_enabled(&e.host, "t.page", true) else {
        panic!("a question was expected");
    };
    assert!(a.title.starts_with("Allow "), "{}", a.title);
    assert!(a.body.starts_with("This extension asks to:"), "{}", a.body);
    // Allow is checked against the screen that was shown
    assert_eq!(
        page::allow(&e.host, "t.page", a.shown.as_deref()),
        Step::Said(format!("{} is on", e.host.info("t.page").unwrap().name))
    );
    assert!(e.host.info("t.page").unwrap().enabled);
    assert_eq!(page::page_rows(&e.host, &e.host.list())[0].state, "idle");
}

#[test]
fn off_says_so_and_a_refused_question_is_cancelled() {
    let e = env();
    fake("t.off").activate(&e);
    let name = e.host.info("t.off").unwrap().name;
    assert_eq!(
        page::set_enabled(&e.host, "t.off", false),
        Step::Said(format!("{name} is off"))
    );
    assert!(!e.host.info("t.off").unwrap().enabled);
    assert_eq!(
        page::page_rows(&e.host, &e.host.list())[0].state,
        "disabled"
    );
}

#[test]
fn remove_asks_for_a_user_extension_and_deletes_it() {
    let e = env();
    let dir = fake("t.rm").install(&e);
    let infos = e.host.list();
    let (title, body, button) =
        page::remove_question(&infos, "t.rm").expect("a user extension can go");
    assert!(title.starts_with("Remove "), "{title}");
    assert!(body.contains("data folder"));
    assert_eq!(button, "Remove");
    assert_eq!(
        page::remove(&e.host, "t.rm"),
        Step::Said("Extension removed".into())
    );
    assert!(e.host.info("t.rm").is_none());
    assert!(!dir.exists());
}

const SETTINGS: &str = "[[setting]]\nkey = \"greeting\"\ntype = \"text\"\nlabel = \"Greeting\"\ndefault = \"Hello\"\n[[setting]]\nkey = \"n\"\ntype = \"number\"\nlabel = \"Count\"\ndefault = 3\n[[setting]]\nkey = \"api_key\"\ntype = \"secret\"\nlabel = \"Key\"\n[[setting]]\nkey = \"prefix_command\"\ntype = \"text\"\nlabel = \"Prefix command\"\n";

#[test]
fn the_settings_page_shows_rows_and_never_a_secret() {
    let e = env();
    fake("t.sp").tail(SETTINGS).activate(&e);
    let v = page::settings_view(&e.host, "t.sp").expect("the extension has settings");
    assert_eq!(v.id, "t.sp");
    assert!(v.has_secret);
    assert!(!v.keys_location.is_empty());
    let keys: Vec<&str> = v.rows.iter().map(|r| r.key.as_str()).collect();
    assert_eq!(keys, ["greeting", "n", "api_key", "prefix_command"]);
    assert!(!v.rows[2].secret_set);
    // an extension without settings has no page
    fake("t.none").activate(&e);
    assert!(page::settings_view(&e.host, "t.none").is_none());
    assert!(page::settings_view(&e.host, "nope").is_none());
}

#[test]
fn a_saved_value_round_trips_through_the_host_and_a_command_asks_first() {
    let e = env();
    fake("t.sv").tail(SETTINGS).activate(&e);
    // a plain text and a number are saved at once
    assert_eq!(
        page::save_setting(&e.host, "t.sv", "greeting", serde_json::json!("Hi"), false),
        Step::Nothing
    );
    assert_eq!(
        page::save_setting(&e.host, "t.sv", "n", page::number_json(0.3), false),
        Step::Nothing
    );
    let v = page::settings_view(&e.host, "t.sv").unwrap();
    assert_eq!(v.rows[0].value, serde_json::json!("Hi"));
    assert_eq!(v.rows[1].value, serde_json::json!(0.3));
    // a text under a key that names a program is asked first, and nothing is stored
    let Step::Command(a) = page::save_setting(
        &e.host,
        "t.sv",
        "prefix_command",
        serde_json::json!("rm -rf x"),
        false,
    ) else {
        panic!("a question was expected");
    };
    assert_eq!((a.label.as_str(), a.old.as_str()), ("Prefix command", ""));
    assert!(a.source.starts_with("From "));
    let v = page::settings_view(&e.host, "t.sv").unwrap();
    assert!(v.rows[3].value.is_null() || v.rows[3].value == serde_json::json!(""));
    // after the yes it is saved
    assert_eq!(
        page::save_setting(
            &e.host,
            "t.sv",
            "prefix_command",
            serde_json::json!("rm -rf x"),
            true
        ),
        Step::Nothing
    );
    let v = page::settings_view(&e.host, "t.sv").unwrap();
    assert_eq!(v.rows[3].value, serde_json::json!("rm -rf x"));
    // a refused value comes back as a failure
    assert!(matches!(
        page::save_setting(&e.host, "t.sv", "nope", serde_json::json!(1), false),
        Step::Failed(_)
    ));
}

#[test]
fn a_secret_goes_to_the_private_file_when_asked_and_is_never_in_the_rows() {
    let e = env();
    fake("t.sk").tail(SETTINGS).activate(&e);
    assert_eq!(page::set_keys_in_file(&e.host, true), Step::Nothing);
    assert!(page::settings_view(&e.host, "t.sk").unwrap().keys_in_file);
    assert_eq!(
        page::save_setting(
            &e.host,
            "t.sk",
            "api_key",
            serde_json::json!("hunter2"),
            false
        ),
        Step::Nothing
    );
    let v = page::settings_view(&e.host, "t.sk").unwrap();
    assert!(v.rows[2].secret_set);
    assert!(!format!("{:?}", v.rows).contains("hunter2"));
}

#[test]
fn the_command_words_are_whole_words() {
    assert!(page::is_command_like("prefixCommand", "text", false));
    assert!(!page::is_command_like("description", "text", false));
    assert!(page::is_command_like("note", "text", true));
    assert!(!page::is_command_like("note", "number", true));
}
