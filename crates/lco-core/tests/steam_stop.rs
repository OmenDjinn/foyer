//! Stopping a Steam game kills the subtree of its `reaper SteamLaunch AppId=<N>` and nothing else.
//! The test spawns its own fake tree (never touches a real Steam): a process that calls itself
//! `reaper` with Steam's arguments, with children below it, plus decoys that must survive.

mod common;
use common::{alive, wait_until};
use lco_core::stop::{StopOptions, StopOutcome, stop_group};
use lco_core::tracker::{SteamPhase, scan};
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};

const APPID: u32 = 4_242_424;

fn children_of(pid: u32) -> Vec<u32> {
    let out = Command::new("pgrep")
        .args(["-P", &pid.to_string()])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| l.trim().parse().ok())
        .collect()
}

fn descendants(pid: u32) -> Vec<u32> {
    let mut all = Vec::new();
    let mut todo = vec![pid];
    while let Some(p) = todo.pop() {
        for c in children_of(p) {
            all.push(c);
            todo.push(c);
        }
    }
    all
}

fn reaper(dir: &Path, appid: u32) -> Child {
    // a process called "steam" (by comm) that lives inside the reaper's tree
    let steam_in = dir.join("steam");
    let _ = std::fs::remove_file(&steam_in);
    std::os::unix::fs::symlink("/bin/sleep", &steam_in).unwrap();
    let script = format!(
        "sleep 600 & {} 600 & sh -c 'sleep 600 & sleep 600' & wait",
        steam_in.display()
    );
    Command::new("bash")
        .arg("-c")
        .arg(format!(
            "exec -a reaper sh -c \"$0\" SteamLaunch AppId={appid} -- \"$@\""
        ))
        .arg(script)
        .stdin(Stdio::null())
        .spawn()
        .unwrap()
}

#[test]
fn stop_kills_the_reaper_subtree_and_spares_steam_and_bystanders() {
    let dir = tempfile::tempdir().unwrap();
    // decoys: the Steam client by name (not in the tree), and an unrelated sleeper
    let steam_exe = dir.path().join("steam-decoy");
    std::os::unix::fs::symlink("/bin/sleep", &steam_exe).unwrap();
    let mut decoy_steam = Command::new("bash")
        .args(["-c", "exec -a steam sleep 600"])
        .stdin(Stdio::null())
        .spawn()
        .unwrap();
    let mut bystander = Command::new("sleep").arg("600").spawn().unwrap();
    let mut other_reaper = reaper(dir.path(), APPID + 1); // another game's reaper
    let mut r = reaper(dir.path(), APPID);
    let rpid = r.id();
    wait_until("the tree is up", || descendants(rpid).len() >= 5);
    let tree = descendants(rpid);
    let steam_inside: Vec<u32> = tree
        .iter()
        .copied()
        .filter(|p| {
            std::fs::read_to_string(format!("/proc/{p}/comm")).is_ok_and(|c| c.trim() == "steam")
        })
        .collect();
    assert_eq!(
        steam_inside.len(),
        1,
        "one process called steam inside the tree"
    );

    // the tracker finds the reaper as a game of its own
    let found = scan(Path::new("/proc"), nix::unistd::getuid().as_raw(), &[]);
    let g = found
        .iter()
        .find(|g| g.uuid == format!("steam-app-{APPID}"))
        .expect("the reaper is a Steam game")
        .clone();
    assert_eq!(g.steam, Some(SteamPhase::Playing));
    assert_eq!(g.steam_appid, Some(APPID));
    assert!(g.can_stop);
    for p in &steam_inside {
        assert!(
            !g.window_pids.contains(&(*p as i32)),
            "steam is no window owner"
        );
        assert!(!g.pids.contains(p));
    }
    for p in tree.iter().filter(|p| !steam_inside.contains(p)) {
        assert!(g.window_pids.contains(&(*p as i32)), "{p} is the game's");
    }

    let res = std::thread::scope(|s| {
        let h = s.spawn(|| stop_group(&g, &StopOptions::default()));
        let st = r.wait().unwrap(); // reap the reaper so it does not stay a zombie
        assert_eq!(st.signal(), Some(9), "the reaper got SIGKILL");
        h.join().unwrap()
    });
    assert!(res.refused.is_none(), "{res:?}");
    assert!(res.terminated.is_empty(), "no SIGTERM");
    assert!(res.group_empty);
    assert_eq!(res.outcome(), StopOutcome::Stopped);
    for p in tree.iter().filter(|p| !steam_inside.contains(p)) {
        wait_until("subtree gone", || !alive(*p));
    }
    assert!(
        alive(steam_inside[0]),
        "a process called steam in the tree is spared"
    );
    assert!(
        decoy_steam.try_wait().unwrap().is_none(),
        "decoy steam lives"
    );
    assert!(bystander.try_wait().unwrap().is_none(), "bystander lives");
    assert!(
        other_reaper.try_wait().unwrap().is_none(),
        "another game's reaper lives"
    );
    // the spared helper and the others are ours to clean up
    let _ = Command::new("kill")
        .arg("-9")
        .arg(steam_inside[0].to_string())
        .status();
    for p in descendants(other_reaper.id()) {
        let _ = Command::new("kill").args(["-9", &p.to_string()]).status();
    }
    for c in [&mut decoy_steam, &mut bystander, &mut other_reaper] {
        let _ = c.kill();
        let _ = c.wait();
    }
}

#[test]
fn a_steam_game_still_launching_is_refused_and_unknown_appid_stops_the_wrapper_group() {
    use lco_core::tracker::RunningGame;
    let mut bystander = Command::new("sleep").arg("600").spawn().unwrap();
    let g = RunningGame {
        uuid: "steam-app-4242425".into(),
        name: "x".into(),
        wrapper_pid: bystander.id(),
        can_stop: true,
        steam_appid: Some(APPID + 99),
        steam: Some(SteamPhase::Launching),
        ..Default::default()
    };
    // no reaper yet: nothing is killed, and it is not reported as closed
    let res = stop_group(&g, &StopOptions::default());
    assert!(res.refused.is_some() && res.killed.is_empty());
    assert!(matches!(res.outcome(), StopOutcome::Refused(_)));
    assert!(bystander.try_wait().unwrap().is_none());
    // no appid (a Lutris game from a Steam shortcut): the wrapper group is killed like any other
    let start = std::fs::read_to_string(format!("/proc/{}/stat", bystander.id()))
        .unwrap()
        .rsplit_once(')')
        .unwrap()
        .1
        .split_whitespace()
        .nth(19)
        .unwrap()
        .parse::<u64>()
        .unwrap();
    let mut unknown = RunningGame {
        steam_appid: None,
        uuid: "steam-unknown".into(),
        ..g
    };
    unknown.pids = vec![bystander.id()];
    unknown.starts.insert(bystander.id(), start);
    let res = stop_group(&unknown, &StopOptions::default());
    assert!(res.refused.is_none() && res.killed.contains(&bystander.id()));
    assert!(res.group_empty);
    let _ = bystander.wait();
}
