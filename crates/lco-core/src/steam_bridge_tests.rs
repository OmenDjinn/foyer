use super::*;

const FULL: &str = r#"{"v":1,"plugin":"0.1.0","at":1000000,"ack":"abc",
    "actions":[{"id":"7","appid":1091500,"action":"LaunchApp","task":"ShowEula",
    "request":"ShowEula","done":0,"total":0,
    "eulas":[{"id":"e1","version":3,"url":"https://x/eula","text":"Agree."}],"since":999}],
    "running":[10,20]}"#;

fn state(json: &str) -> BridgeState {
    serde_json::from_str(json).unwrap()
}

#[test]
fn parses_a_full_state() {
    let s = state(FULL);
    assert_eq!(s.v, 1);
    assert_eq!(s.plugin, "0.1.0");
    assert_eq!(s.at, 1_000_000);
    assert_eq!(s.ack.as_deref(), Some("abc"));
    assert_eq!(s.running, vec![10, 20]);
    let a = &s.actions[0];
    assert_eq!((a.id.as_str(), a.appid, a.since), ("7", 1_091_500, 999));
    assert_eq!(a.request.as_deref(), Some("ShowEula"));
    assert_eq!(
        a.eulas,
        vec![Eula {
            id: "e1".into(),
            version: 3,
            url: "https://x/eula".into(),
            text: "Agree.".into()
        }]
    );
}

#[test]
fn unknown_fields_are_ignored_and_missing_ones_default() {
    let s = state(r#"{"future":[1,2],"at":5,"actions":[{"id":"1","appid":3,"newthing":{}}]}"#);
    assert_eq!(s.at, 5);
    assert_eq!(s.ack, None);
    assert!(s.running.is_empty());
    assert_eq!(s.actions[0].task, "");
    assert_eq!(s.actions[0].request, None);
    assert!(s.actions[0].eulas.is_empty());
    assert_eq!(state("{}"), BridgeState::default());
}

#[test]
fn numbers_may_be_strings_or_null() {
    let s = state(
        r#"{"at":"42","actions":[{"id":"9","appid":"12","done":"3","total":null,"task":null}]}"#,
    );
    assert_eq!(s.at, 42);
    let a = &s.actions[0];
    assert_eq!((a.appid, a.done, a.total, a.task.as_str()), (12, 3, 0, ""));
}

#[test]
fn read_state_reads_the_file_and_tolerates_bad_ones() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(read_state(d.path()), None);
    std::fs::write(d.path().join(STATE_FILE), "{not json").unwrap();
    assert_eq!(read_state(d.path()), None);
    std::fs::write(d.path().join(STATE_FILE), FULL).unwrap();
    assert_eq!(read_state(d.path()).unwrap().plugin, "0.1.0");
    assert_eq!(read_state(&d.path().join("nope")), None);
}

#[test]
fn alive_within_six_seconds() {
    let s = BridgeState {
        at: 100_000,
        ..Default::default()
    };
    assert!(alive(&s, 100_000));
    assert!(alive(&s, 106_000));
    assert!(!alive(&s, 106_001));
    assert!(alive(&s, 95_000), "a clock a little behind is still alive");
    assert!(
        !alive(&BridgeState::default(), 1_000),
        "no heartbeat at all"
    );
}

#[test]
fn an_answer_carries_the_time_and_can_be_cleared() {
    let d = tempfile::tempdir().unwrap();
    let before = now_ms();
    let n = answer(d.path(), "7", Answer::EulaAccept).unwrap();
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(d.path().join(ANSWER_FILE)).unwrap())
            .unwrap();
    assert_eq!(v["nonce"], n);
    assert_eq!(v["do"], "eula-accept");
    let at = v["at"].as_u64().unwrap();
    assert!(at >= before && at <= now_ms());
    clear_answer(d.path());
    assert!(!d.path().join(ANSWER_FILE).exists());
    clear_answer(d.path());
    clear_answer(&d.path().join("nope"));
}

#[test]
fn dir_follows_the_runtime_dir_then_tmp() {
    assert_eq!(
        dir_from(Some("/run/user/1000".into()), 1000),
        PathBuf::from("/run/user/1000/lutris-console/steam")
    );
    assert_eq!(
        dir_from(None, 1000),
        PathBuf::from("/tmp/lutris-console-1000/steam")
    );
    assert_eq!(
        dir_from(Some("".into()), 7),
        PathBuf::from("/tmp/lutris-console-7/steam")
    );
}

fn action(id: &str, appid: u32, task: &str, request: Option<&str>) -> SteamAction {
    SteamAction {
        id: id.into(),
        appid,
        action: "LaunchApp".into(),
        task: task.into(),
        request: request.map(Into::into),
        done: 4,
        total: 9,
        ..Default::default()
    }
}

fn with(actions: Vec<SteamAction>) -> BridgeState {
    BridgeState {
        actions,
        ..Default::default()
    }
}

#[test]
fn eula_request_is_an_eula_prompt() {
    let s = state(FULL);
    match pending_prompt(&s, None).unwrap() {
        Prompt::Eula {
            action_id,
            appid,
            eulas,
        } => {
            assert_eq!(
                (action_id.as_str(), appid, eulas.len()),
                ("7", 1_091_500, 1)
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn shader_task_or_request_is_a_shader_prompt_with_progress() {
    let by_task = with(vec![action("1", 5, SHADER_TASK, None)]);
    assert_eq!(
        pending_prompt(&by_task, Some(5)),
        Some(Prompt::Shaders {
            action_id: "1".into(),
            appid: 5,
            done: 4,
            total: 9
        })
    );
    let by_request = with(vec![action(
        "2",
        5,
        "Starting",
        Some("ProcessingShaderCache"),
    )]);
    assert!(matches!(
        pending_prompt(&by_request, None),
        Some(Prompt::Shaders { .. })
    ));
}

#[test]
fn other_requests_are_reported_as_they_are() {
    let s = with(vec![action(
        "3",
        8,
        "ShowLaunchOption",
        Some("ShowLaunchOption"),
    )]);
    assert_eq!(
        pending_prompt(&s, None),
        Some(Prompt::Other {
            action_id: "3".into(),
            appid: 8,
            request: "ShowLaunchOption".into()
        })
    );
}

#[test]
fn no_prompt_for_a_plain_launch_or_blank_request() {
    assert_eq!(
        pending_prompt(&with(vec![action("1", 5, "CreatingProcess", None)]), None),
        None
    );
    assert_eq!(
        pending_prompt(&with(vec![action("1", 5, "Starting", Some("  "))]), None),
        None
    );
    assert_eq!(pending_prompt(&BridgeState::default(), None), None);
}

#[test]
fn the_appid_filter_picks_only_that_games_prompt() {
    let s = with(vec![
        action("1", 5, SHADER_TASK, None),
        action("2", 6, "ShowEula", Some("ShowEula")),
    ]);
    assert!(matches!(
        pending_prompt(&s, Some(6)),
        Some(Prompt::Eula { appid: 6, .. })
    ));
    assert!(matches!(
        pending_prompt(&s, Some(5)),
        Some(Prompt::Shaders { appid: 5, .. })
    ));
    assert_eq!(pending_prompt(&s, Some(7)), None);
    assert!(matches!(
        pending_prompt(&s, None),
        Some(Prompt::Shaders { appid: 5, .. })
    ));
}

#[test]
fn answer_writes_the_file_atomically_with_a_fresh_nonce() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path().join("lutris-console").join("steam");
    let n1 = answer(&dir, "42", Answer::EulaAccept).unwrap();
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join(ANSWER_FILE)).unwrap()).unwrap();
    assert_eq!(v["v"], 1);
    assert_eq!(v["id"], "42");
    assert_eq!(v["do"], "eula-accept");
    assert_eq!(v["nonce"], n1.as_str());
    assert!(!n1.is_empty());
    let n2 = answer(&dir, "42", Answer::Cancel).unwrap();
    assert_ne!(n1, n2);
    let v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join(ANSWER_FILE)).unwrap()).unwrap();
    assert_eq!(v["do"], "cancel");
    // no temporary file is left behind
    let names: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(names, vec![ANSWER_FILE.to_string()]);
}

#[test]
fn every_answer_has_its_wire_name() {
    let names: Vec<_> = [
        Answer::EulaAccept,
        Answer::EulaDecline,
        Answer::SkipShaders,
        Answer::Cancel,
        Answer::ShowSteam,
    ]
    .map(Answer::name)
    .to_vec();
    assert_eq!(
        names,
        [
            "eula-accept",
            "eula-decline",
            "skip-shaders",
            "cancel",
            "show-steam"
        ]
    );
}

#[test]
fn acked_matches_the_last_nonce_only() {
    let s = BridgeState {
        ack: Some("n1".into()),
        ..Default::default()
    };
    assert!(acked(&s, "n1"));
    assert!(!acked(&s, "n2"));
    assert!(!acked(&BridgeState::default(), "n1"));
}
