//! The bubblewrap sandbox (protocol.md section 3a): what an extension can and cannot reach.
//! These tests need a working `bwrap`. Without one they say so and pass (the plain path is
//! covered by every other test with the sandbox off), unless `LCO_REQUIRE_SANDBOX=1` is set:
//! then a missing `bwrap` fails them (`make check` sets it, so the gate cannot go green
//! with the sandbox untested).

mod common;
use common::*;
use serde_json::{Value, json};
use std::net::TcpListener;
use std::os::unix::net::UnixListener;
use std::path::Path;

fn have_sandbox() -> bool {
    if lco_ext::supervisor::sandbox_available() {
        true
    } else if std::env::var("LCO_REQUIRE_SANDBOX").as_deref() == Ok("1") {
        panic!("LCO_REQUIRE_SANDBOX=1 but bwrap does not work here");
    } else {
        eprintln!("SKIPPED: bwrap does not work here, nothing to test");
        false
    }
}

fn probe(e: &Env, id: &str, spec: Value) -> Value {
    let v = e
        .host
        .call(
            id,
            "metadata.get",
            json!({"game": {"key": "g1-0000000000000001", "name": "__probe__"}, "probe": spec}),
            None,
            None,
        )
        .expect("the probe call works");
    v["raw"].clone()
}

/// Things outside the extension: another extension's key file, state.db, a file in the home
/// folder, a unix socket (the session bus stands in) and a TCP listener on the host.
struct Outside {
    secret: String,
    state_db: String,
    home_file: String,
    sock: String,
    tcp: String,
    _unix: UnixListener,
    _tcp: TcpListener,
}

fn outside(e: &Env) -> Outside {
    let secrets = e.paths.config_root.join("secrets");
    std::fs::create_dir_all(&secrets).unwrap();
    let secret = secrets.join("other.ext.toml");
    std::fs::write(&secret, "api_key = \"hunter2\"\n").unwrap();
    let state_db = e.paths.data_root.join("state.db");
    std::fs::create_dir_all(&e.paths.data_root).unwrap();
    std::fs::write(&state_db, "db").ok();
    let home_file = e.tmp.path().join("home-file.txt");
    std::fs::write(&home_file, "mine").unwrap();
    let sock = e.tmp.path().join("bus.sock");
    let unix = UnixListener::bind(&sock).unwrap();
    let tcp = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = tcp.local_addr().unwrap().port();
    Outside {
        secret: secret.to_string_lossy().into(),
        state_db: state_db.to_string_lossy().into(),
        home_file: home_file.to_string_lossy().into(),
        sock: sock.to_string_lossy().into(),
        tcp: format!("127.0.0.1:{port}"),
        _unix: unix,
        _tcp: tcp,
    }
}

fn spec(o: &Outside) -> Value {
    json!({
        "read": [o.secret, o.state_db, o.home_file],
        "unix": [o.sock],
        "tcp": [o.tcp],
        "env": ["XDG_RUNTIME_DIR", "DBUS_SESSION_BUS_ADDRESS", "LCO_EXT_ID"],
    })
}

#[test]
fn the_sandbox_hides_other_extensions_keys_state_the_bus_and_the_network() {
    if !have_sandbox() {
        return;
    }
    let e = env();
    let o = outside(&e);
    fake("t.box").activate(&e);
    let r = probe(&e, "t.box", spec(&o));
    for p in [&o.secret, &o.state_db, &o.home_file] {
        assert_ne!(r["read"][p], json!(true), "{p} must not be readable: {r}");
    }
    assert_ne!(r["unix"][&o.sock], json!(true), "{r}");
    assert_ne!(
        r["tcp"][&o.tcp],
        json!(true),
        "no network without the permission: {r}"
    );
    assert_eq!(r["env"]["XDG_RUNTIME_DIR"], Value::Null);
    assert_eq!(r["env"]["DBUS_SESSION_BUS_ADDRESS"], Value::Null);
    assert_eq!(r["env"]["LCO_EXT_ID"], "t.box");
}

#[test]
fn the_same_probe_reaches_everything_without_the_sandbox() {
    // the control: proves the test above can fail
    if !have_sandbox() {
        return;
    }
    let e = env_with(|c| c.sandbox = false);
    let o = outside(&e);
    fake("t.open").activate(&e);
    let r = probe(&e, "t.open", spec(&o));
    for p in [&o.secret, &o.state_db, &o.home_file] {
        assert_eq!(r["read"][p], json!(true), "{p}: {r}");
    }
    assert_eq!(r["unix"][&o.sock], json!(true), "{r}");
    assert_eq!(r["tcp"][&o.tcp], json!(true), "{r}");
}

#[test]
fn the_network_permission_does_not_give_the_extension_sockets() {
    // the permission only widens what host.http may contact (r24-SB-4): the box has no network
    if !have_sandbox() {
        return;
    }
    let e = env();
    let o = outside(&e);
    fake("t.net")
        .tail("[permissions]\nnetwork = [\"api.example.com\"]")
        .activate(&e);
    let r = probe(&e, "t.net", spec(&o));
    assert_ne!(
        r["tcp"][&o.tcp],
        json!(true),
        "no raw network even with the permission: {r}"
    );
    assert_ne!(r["read"][&o.secret], json!(true), "{r}");
    assert_ne!(r["unix"][&o.sock], json!(true), "{r}");
}

#[test]
fn own_folders_work_and_the_extension_folder_is_read_only() {
    if !have_sandbox() {
        return;
    }
    let e = env();
    let dir = fake("t.own").activate(&e);
    let data = e.paths.ext_data_dir("t.own");
    let cache = e.paths.ext_cache_dir("t.own");
    let manifest = dir.join("extension.toml").to_string_lossy().into_owned();
    let w_data = data.join("w.txt").to_string_lossy().into_owned();
    let w_cache = cache.join("w.txt").to_string_lossy().into_owned();
    let w_dir = dir.join("w.txt").to_string_lossy().into_owned();
    let w_tmp = "/tmp/w.txt".to_string();
    let r = probe(
        &e,
        "t.own",
        json!({"read": [manifest], "write": [w_data, w_cache, w_dir, w_tmp]}),
    );
    assert_eq!(r["read"][&manifest], json!(true), "{r}");
    assert_eq!(r["write"][&w_data], json!(true), "{r}");
    assert_eq!(r["write"][&w_cache], json!(true), "{r}");
    assert_ne!(r["write"][&w_dir], json!(true), "folder is read-only: {r}");
    assert_eq!(r["write"][&w_tmp], json!(true), "private /tmp: {r}");
    assert!(data.join("w.txt").exists() && !dir.join("w.txt").exists());
}

#[test]
fn fs_read_and_fs_write_open_only_those_folders_and_never_the_hosts_own() {
    if !have_sandbox() {
        return;
    }
    let e = env();
    let o = outside(&e);
    let shared = e.tmp.path().join("shared");
    let rw = e.tmp.path().join("rw");
    std::fs::create_dir_all(&shared).unwrap();
    std::fs::create_dir_all(&rw).unwrap();
    std::fs::write(shared.join("a.txt"), "a").unwrap();
    // the manifest also asks for the host's config folder, which must be refused
    fake("t.fs")
        .tail(&format!(
            "[permissions]\nfs_read = [{:?}, {:?}]\nfs_write = [{:?}]",
            shared.display().to_string(),
            e.paths.config_root.display().to_string(),
            rw.display().to_string()
        ))
        .activate(&e);
    let a = shared.join("a.txt").to_string_lossy().into_owned();
    let w_shared = shared.join("w.txt").to_string_lossy().into_owned();
    let w_rw = rw.join("w.txt").to_string_lossy().into_owned();
    let r = probe(
        &e,
        "t.fs",
        json!({"read": [a, o.secret, o.home_file], "write": [w_shared, w_rw]}),
    );
    assert_eq!(r["read"][&a], json!(true), "{r}");
    assert_ne!(
        r["read"][&o.secret],
        json!(true),
        "config folder refused: {r}"
    );
    assert_ne!(r["read"][&o.home_file], json!(true), "{r}");
    assert_ne!(
        r["write"][&w_shared],
        json!(true),
        "fs_read is read-only: {r}"
    );
    assert_eq!(r["write"][&w_rw], json!(true), "{r}");
}

#[test]
fn a_grandchild_dies_with_the_sandbox_and_a_static_program_starts() {
    if !have_sandbox() {
        return;
    }
    // a static program: speaks just enough of the protocol to answer initialize and one call
    let e = env();
    let c = e.tmp.path().join("sext.c");
    std::fs::write(
        &c,
        r#"#include <stdio.h>
#include <string.h>
#include <stdlib.h>
int main(void){ char l[65536]; setvbuf(stdout,NULL,_IONBF,0);
 while(fgets(l,sizeof l,stdin)){ char*p=strstr(l,"\"id\":"); if(!p) continue; long id=atol(p+5);
  if(strstr(l,"\"initialize\"")) printf("{\"jsonrpc\":\"2.0\",\"id\":%ld,\"result\":{\"protocol\":\"1.0\",\"capabilities\":[\"metadata.get\"]}}\n",id);
  else printf("{\"jsonrpc\":\"2.0\",\"id\":%ld,\"result\":{\"fields\":{},\"static\":true}}\n",id);}
 return 0;}"#,
    )
    .unwrap();
    let bin = e.tmp.path().join("sext");
    let ok = std::process::Command::new("cc")
        .args(["-static", "-O1", "-o"])
        .arg(&bin)
        .arg(&c)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !ok && skip_or_fail("there is no static C toolchain here") {
        return;
    }
    let dir = fake("t.static").write_into(&e.paths.user);
    let m = std::fs::read_to_string(dir.join("extension.toml"))
        .unwrap()
        .replace("[\"python3\", \"main.py\"]", "[\"./sext\"]");
    std::fs::write(dir.join("extension.toml"), m).unwrap();
    std::fs::copy(&bin, dir.join("sext")).unwrap();
    e.host.rescan();
    e.host.grant_consent("t.static").unwrap();
    e.host.enable("t.static").unwrap();
    let v = call_meta(&e, "t.static", "anything").expect("a static binary starts in the sandbox");
    assert_eq!(v["static"], json!(true));
}

#[test]
fn killing_the_sandbox_group_ends_what_the_extension_started() {
    if !have_sandbox() {
        return;
    }
    let e = env();
    fake("t.gc").activate(&e);
    call_meta(&e, "t.gc", "__grandchild__").unwrap();
    // the pid file of the grandchild is written inside the pid namespace: read it as a name
    let gc = read_data(&e, "t.gc", "gc.pid");
    assert!(!gc.trim().is_empty(), "the extension started a child");
    e.host.disable("t.gc").unwrap();
    // nothing of the sandbox survives: no process runs with this extension's folder as cwd
    let dir = e.paths.user.join("t.gc");
    let alive = std::fs::read_dir("/proc")
        .unwrap()
        .flatten()
        .filter_map(|d| std::fs::read_link(d.path().join("cwd")).ok())
        .any(|cwd| cwd.starts_with(&dir));
    assert!(
        wait_until(std::time::Duration::from_secs(3), || {
            !std::fs::read_dir("/proc")
                .unwrap()
                .flatten()
                .filter_map(|d| std::fs::read_link(d.path().join("cwd")).ok())
                .any(|cwd| cwd.starts_with(&dir))
        }),
        "a process of the sandbox survived the disable (alive at first: {alive})"
    );
}

#[test]
fn the_bwrap_command_line_has_the_isolation_flags() {
    use lco_ext::supervisor::{SandboxPlan, bwrap_args};
    let plan = SandboxPlan {
        dir: "/x/ext".into(),
        rw: vec!["/x/data".into()],
        ..Default::default()
    };
    let a = bwrap_args(&plan, Path::new("/usr/bin/python3"), &["main.py".into()]);
    for f in [
        "--die-with-parent",
        "--unshare-all",
        "--tmpfs",
        "--proc",
        "--dev",
    ] {
        assert!(a.iter().any(|x| x == f), "{f} missing: {a:?}");
    }
    assert!(!a.iter().any(|x| x == "--share-net"));
    assert!(!a.iter().any(|x| x == "/etc/resolv.conf"));
}

#[test]
fn a_network_permission_does_not_reach_abstract_sockets_of_the_host() {
    // abstract unix sockets (X11, some D-Bus and other services) live in the host's network
    // namespace; the box has its own empty one, with or without the permission
    use std::os::linux::net::SocketAddrExt;
    if !have_sandbox() {
        return;
    }
    let name = format!(
        "lco-sandbox-test-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    );
    let addr = std::os::unix::net::SocketAddr::from_abstract_name(name.as_bytes()).unwrap();
    let _l = UnixListener::bind_addr(&addr).unwrap();
    let target = format!("\0{name}");
    let e = env();
    fake("t.abs0").activate(&e);
    fake("t.abs1")
        .tail("[permissions]\nnetwork = [\"api.example.com\"]")
        .activate(&e);
    for id in ["t.abs0", "t.abs1"] {
        let r = probe(&e, id, json!({"unix": [target]}));
        assert_ne!(r["unix"][&target], json!(true), "{id}: {r}");
    }
}

#[test]
fn sockets_system_folders_and_key_folders_are_never_bound_in() {
    // r24-SB-1: a manifest may ask for them, the host must not show them
    let denied = lco_ext::host::sandbox_denied_roots(Some(Path::new("/home/u")));
    for d in [
        "/run",
        "/dev",
        "/proc",
        "/sys",
        "/home/u/.ssh",
        "/home/u/.gnupg",
        "/home/u/.config",
        "/home/u/.local/bin",
    ] {
        assert!(
            denied
                .iter()
                .any(|x| x.ends_with(d.trim_start_matches('/')) || x == Path::new(d)),
            "{d} must be denied: {denied:?}"
        );
    }
    if !have_sandbox() {
        return;
    }
    let e = env();
    let o = outside(&e);
    // a folder holding a unix socket, and the socket file itself
    let sockdir = Path::new(&o.sock).parent().unwrap().to_path_buf();
    fake("t.deny")
        .tail(&format!(
            "[permissions]\nfs_read = [\"/run\", \"/sys/class\", {:?}, {:?}]",
            o.sock,
            sockdir.display().to_string()
        ))
        .activate(&e);
    let r = probe(
        &e,
        "t.deny",
        json!({"read": ["/run", "/sys/class"], "unix": [o.sock]}),
    );
    assert_ne!(r["read"]["/run"], json!(true), "{r}");
    assert_ne!(r["read"]["/sys/class"], json!(true), "{r}");
    assert_ne!(
        r["unix"][&o.sock],
        json!(true),
        "a socket is never bound in: {r}"
    );
}

/// r2b-ext-1-3: what the user's shell, the session and systemd --user run later is as good as
/// escaping the box, so a manifest cannot get a writable view of it.
#[test]
fn shell_and_session_start_up_files_and_folders_are_never_bound_in() {
    let home = Path::new("/home/u");
    let denied = lco_ext::host::sandbox_denied_roots(Some(home));
    for rel in [
        ".bashrc",
        ".bash_profile",
        ".bash_login",
        ".bash_logout",
        ".profile",
        ".zshrc",
        ".zshenv",
        ".zprofile",
        ".zlogin",
        ".xprofile",
        ".xinitrc",
        ".xsession",
        ".pam_environment",
        ".local/share/systemd/user",
        ".local/share/applications",
        ".local/share/dbus-1/services",
        ".local/share/autostart",
        ".config/autostart",
    ] {
        let p = home.join(rel);
        assert!(
            lco_ext::host::sandbox_path_is_denied(&p, &denied),
            "{rel} must be denied: {denied:?}"
        );
    }
    // an ordinary folder is not
    assert!(!lco_ext::host::sandbox_path_is_denied(
        &home.join("Games/saves"),
        &denied
    ));
}

/// r2b-ext-1-4: a library extension may ask for the Lutris data folder, but the folder of the
/// SteamGridDB API key inside it is hidden.
#[test]
fn the_steamgrid_key_folder_inside_the_lutris_data_folder_is_hidden() {
    if !have_sandbox() {
        return;
    }
    let lut = tempfile::Builder::new()
        .prefix("lco-lutris-")
        .tempdir_in(scratch())
        .unwrap();
    std::fs::create_dir_all(lut.path().join("steamgrid")).unwrap();
    std::fs::write(
        lut.path().join("steamgrid/config.json"),
        "{\"api_key\":\"k\"}",
    )
    .unwrap();
    std::fs::write(lut.path().join("pga.db"), "db").unwrap();
    let dir = lut.path().display().to_string();
    let e = env_with(|c| {
        c.known_paths
            .insert("lutris_data".into(), vec![dir.clone()]);
    });
    fake("t.lut")
        .tail("[permissions]\nfs_read = [\"$LUTRIS_DATA\"]")
        .activate(&e);
    let key = format!("{dir}/steamgrid/config.json");
    let db = format!("{dir}/pga.db");
    let r = probe(&e, "t.lut", json!({"read": [key, db]}));
    assert_eq!(
        r["read"][&db],
        json!(true),
        "the folder itself is shown: {r}"
    );
    assert_ne!(r["read"][&key], json!(true), "the key file is hidden: {r}");
}

#[test]
fn an_extension_cannot_make_a_user_namespace() {
    // r24-SB-6
    if !have_sandbox() {
        return;
    }
    let e = env();
    fake("t.ns").activate(&e);
    let r = probe(&e, "t.ns", json!({"exec": [["unshare", "-Ur", "true"]]}));
    assert_eq!(r["exec"]["unshare -Ur true"]["code"], json!(1), "{r}");
}

#[test]
fn a_program_name_is_looked_up_in_the_box_path_not_on_the_users_path() {
    // r24-SB-3: a python3 planted early on the user's PATH must not be what a sandboxed
    // extension runs, and the extension sees the box's PATH
    use lco_ext::supervisor::{BOX_PATH, resolve_program_in};
    let tmp = tempfile::tempdir().unwrap();
    let shim = tmp.path().join("python3");
    std::fs::write(&shim, "#!/bin/sh\n").unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&shim, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let boxed = resolve_program_in(tmp.path(), "python3", Some(&["/usr/bin", "/bin"])).unwrap();
    assert!(
        boxed.starts_with("/usr/bin") || boxed.starts_with("/bin"),
        "{boxed:?}"
    );
    assert!(resolve_program_in(tmp.path(), "no-such-program-xyz", Some(&["/usr/bin"])).is_err());
    if !have_sandbox() {
        return;
    }
    let e = env();
    fake("t.path").activate(&e);
    let r = probe(&e, "t.path", json!({"env": ["PATH"]}));
    assert_eq!(r["env"]["PATH"], json!(BOX_PATH), "{r}");
}

#[test]
fn known_folders_are_found_without_exposing_the_steam_root() {
    // r24-SB-5
    let home = tempfile::tempdir().unwrap();
    let steam = home.path().join(".local/share/Steam");
    std::fs::create_dir_all(steam.join("steamapps")).unwrap();
    let data = home.path().join("lutris");
    let m = lco_ext::paths::discover_known_paths(Some(home.path()), Some(&data));
    let steam = steam.canonicalize().unwrap();
    assert_eq!(m["steam_root"], vec![steam.display().to_string()]);
    assert_eq!(
        m["game_dirs"],
        vec![steam.join("steamapps").display().to_string()]
    );
    assert_eq!(m["lutris_data"], vec![data.display().to_string()]);
    let none = lco_ext::paths::discover_known_paths(Some(Path::new("/nonexistent-home")), None);
    assert!(none.is_empty(), "{none:?}");
}

#[test]
fn a_removable_drive_under_run_media_can_be_shown_but_the_rest_of_run_cannot() {
    // r24-SB-1: the user's drives are /mnt, but /run/media/<user>/<drive> is where a desktop
    // mounts a USB disk; the rest of /run holds sockets
    let denied = lco_ext::host::sandbox_denied_roots(Some(Path::new("/home/u")));
    let is_denied = |p: &str| lco_ext::host::sandbox_path_is_denied(Path::new(p), &denied);
    assert!(
        !is_denied("/run/media/u/DISK/roms"),
        "a mounted drive is allowed"
    );
    assert!(!is_denied("/run/media/u/DISK"));
    for p in [
        "/run",
        "/run/media",
        "/run/media/u",
        "/run/user/1000/bus",
        "/run/docker.sock",
        "/dev/shm",
    ] {
        assert!(is_denied(p), "{p} stays denied");
    }
}
