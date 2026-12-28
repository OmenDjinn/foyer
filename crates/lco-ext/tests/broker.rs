//! The brokered services as an extension sees them: host.http, host.exec, host.paths, secrets,
//! private cache and state. HTTP goes to a local mock server only.

mod common;
use common::mock::{Mock, Resp};
use common::*;
use lco_ext::broker::{self, Broker, BrokerTuning, TokenBucket, UreqTransport};
use lco_ext::cache::Cache;
use lco_ext::manifest::Permissions;
use lco_ext::paths::PathVars;
use lco_ext::secrets::Redactor;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

const NET: &str = "[permissions]\nnetwork = [\"api.example.test\", \"*.cdn.example.test\"]\n[metadata]\nfields = [\"x.t.net.note\"]\nrate_per_s = 20\n[[field]]\nid = \"note\"\nlabel = \"N\"\nkind = \"text\"";

fn net_env(mock: &Mock) -> Env {
    let addr = mock.addr;
    env_with(move |c| {
        for n in [
            "api.example.test",
            "img.cdn.example.test",
            "evil.example",
            "a.cdn.example.test",
        ] {
            c.net_override.insert(n.into(), addr);
        }
    })
}

#[test]
fn allowed_get_works_with_default_user_agent_and_no_cookies() {
    let m = Mock::start(|r| Resp::ok(&format!("hello {}", r.path)));
    let e = net_env(&m);
    fake("t.net").tail(NET).activate(&e);
    let r = host_call(
        &e,
        "t.net",
        "host.http",
        json!({"url": "https://api.example.test/a/b?x=1", "headers": {"Cookie": "s=1", "Host": "evil.example", "X-Thing": "1", "Content-Length": "9"}}),
    );
    assert_eq!(r["result"]["status"], 200, "{r}");
    assert_eq!(r["result"]["body"], "hello /a/b?x=1");
    assert_eq!(r["result"]["from_cache"], false);
    let req = m.last();
    assert_eq!(
        req.header("host"),
        Some("api.example.test"),
        "Host header is the real name, extension cannot override it"
    );
    assert!(req.header("cookie").is_none());
    assert_eq!(req.header("x-thing"), Some("1"));
    let ua = req.header("user-agent").unwrap();
    assert!(
        ua.starts_with("Foyer/") && ua.contains("(t.net/1.0.0)"),
        "{ua}"
    );
    // the extension may set its own
    host_call(
        &e,
        "t.net",
        "host.http",
        json!({"url": "https://api.example.test/", "headers": {"user-agent": "mine/1"}}),
    );
    assert_eq!(m.last().header("user-agent"), Some("mine/1"));
}

#[test]
fn network_permission_scheme_and_host_allowlist_are_enforced() {
    let m = Mock::start(|_| Resp::ok("x"));
    let e = net_env(&m);
    fake("t.net").tail(NET).activate(&e);
    fake("t.nonet").activate(&e);
    for (url, why) in [
        ("https://evil.example/", "not in list"),
        ("http://api.example.test/", "plain http"),
        ("https://api.example.test.evil.example/", "suffix trick"),
        ("https://xapi.example.test/", "prefix trick"),
        ("https://cdn.example.test/", "wildcard needs a subdomain"),
        ("https://user:pw@api.example.test/", "credentials in url"),
        ("file:///etc/passwd", "file scheme"),
        ("ftp://api.example.test/", "ftp"),
    ] {
        let r = host_call(&e, "t.net", "host.http", json!({"url": url}));
        assert_eq!(err_code(&r), -32005, "{why}: {r}");
    }
    assert_eq!(m.count(), 0, "nothing was sent for a refused request");
    // no network permission at all
    let r = host_call(
        &e,
        "t.nonet",
        "host.http",
        json!({"url": "https://api.example.test/"}),
    );
    assert_eq!(err_code(&r), -32005);
    // wildcard subdomain is fine
    let r = host_call(
        &e,
        "t.net",
        "host.http",
        json!({"url": "https://img.cdn.example.test/p.png"}),
    );
    assert_eq!(r["result"]["status"], 200, "{r}");
    // bad params
    assert_eq!(
        err_code(&host_call(&e, "t.net", "host.http", json!({}))),
        -32602
    );
    assert_eq!(
        err_code(&host_call(
            &e,
            "t.net",
            "host.http",
            json!({"url": "not a url"})
        )),
        -32602
    );
}

#[test]
fn redirects_are_followed_hop_by_hop_and_a_bad_hop_is_refused() {
    let m = Mock::start(|r| match r.path.as_str() {
        "/to-evil" => Resp::redirect("https://evil.example/steal"),
        "/to-cdn" => Resp::redirect("https://img.cdn.example.test/img"),
        "/rel" => Resp::redirect("/final"),
        "/http" => Resp::redirect("http://api.example.test/final"),
        "/loop" => Resp::redirect("/loop"),
        "/final" | "/img" => Resp::ok(&format!("landed {}", r.header("host").unwrap_or(""))),
        _ => Resp::status(404, "no"),
    });
    let e = net_env(&m);
    fake("t.net").tail(NET).activate(&e);
    let go = |p: &str| {
        host_call(
            &e,
            "t.net",
            "host.http",
            json!({"url": format!("https://api.example.test{p}")}),
        )
    };
    assert_eq!(err_code(&go("/to-evil")), -32005);
    assert!(
        !m.hits.lock().unwrap().iter().any(|h| h.path == "/steal"),
        "the bad hop was never requested"
    );
    assert_eq!(
        go("/to-cdn")["result"]["body"],
        "landed img.cdn.example.test"
    );
    assert_eq!(go("/rel")["result"]["body"], "landed api.example.test");
    assert_eq!(
        err_code(&go("/http")),
        -32005,
        "a hop to plain http is refused"
    );
    let r = go("/loop");
    assert_eq!(err_code(&r), -32004, "{r}");
    assert!(
        m.hits
            .lock()
            .unwrap()
            .iter()
            .filter(|h| h.path == "/loop")
            .count()
            <= 6
    );
}

#[test]
fn size_and_time_caps() {
    let m = Mock::start(|r| match r.path.as_str() {
        "/big" => Resp {
            status: 200,
            headers: vec![],
            body: vec![b'a'; 3 * 1024 * 1024],
            delay: Duration::ZERO,
        },
        "/small" => Resp::ok(&"b".repeat(5000)),
        "/slow" => Resp {
            delay: Duration::from_millis(1500),
            ..Resp::ok("late")
        },
        "/bin" => Resp {
            status: 200,
            headers: vec![],
            body: vec![0xff, 0x00, 0xfe, 0x01],
            delay: Duration::ZERO,
        },
        _ => Resp::status(404, ""),
    });
    let e = net_env(&m);
    fake("t.net").tail(NET).activate(&e);
    let go = |p: &str, extra: Value| {
        let mut v = json!({"url": format!("https://api.example.test{p}")});
        v.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        host_call(&e, "t.net", "host.http", v)
    };
    assert_eq!(
        err_code(&go("/big", json!({}))),
        -32602,
        "over the 2 MiB default"
    );
    assert_eq!(
        go("/big", json!({"max_bytes": 4 * 1024 * 1024}))["result"]["status"],
        200
    );
    assert_eq!(err_code(&go("/small", json!({"max_bytes": 1000}))), -32602);
    assert_eq!(err_code(&go("/slow", json!({"timeout_ms": 300}))), -32004);
    assert_eq!(
        go("/slow", json!({"timeout_ms": 5000}))["result"]["body"],
        "late"
    );
    // non-UTF-8 comes back as base64
    let r = go("/bin", json!({}));
    assert_eq!(r["result"]["body_b64"], "/wD+AQ==");
    // POST with a body and base64 body
    let r = host_call(
        &e,
        "t.net",
        "host.http",
        json!({"url": "https://api.example.test/echo", "method": "POST", "body": "hi"}),
    );
    assert_eq!(r["result"]["status"], 404);
    assert_eq!(m.last().method, "POST");
    assert_eq!(m.last().body, b"hi");
    host_call(
        &e,
        "t.net",
        "host.http",
        json!({"url": "https://api.example.test/echo", "method": "POST", "body_b64": "/wD+AQ=="}),
    );
    assert_eq!(m.last().body, vec![0xff, 0x00, 0xfe, 0x01]);
    assert_eq!(
        err_code(&host_call(
            &e,
            "t.net",
            "host.http",
            json!({"url": "https://api.example.test/", "method": "TRACE"})
        )),
        -32602
    );
}

#[test]
fn rate_limit_waits_then_fails_with_32003() {
    let m = Mock::start(|_| Resp::ok("x"));
    let e = net_env(&m);
    fake("t.net")
        .tail(&NET.replace("rate_per_s = 20", "rate_per_s = 0.1"))
        .activate(&e);
    let mut codes = vec![];
    for _ in 0..5 {
        let r = host_call(
            &e,
            "t.net",
            "host.http",
            json!({"url": "https://api.example.test/"}),
        );
        codes.push(if r.get("result").is_some() {
            0
        } else {
            err_code(&r)
        });
    }
    // burst of 3, then 0.1/s means a 10 s wait, which is more than the 300 ms test wait
    assert_eq!(codes, vec![0, 0, 0, -32003, -32003]);
    assert_eq!(m.count(), 3);
}

fn direct_broker(m: &Mock, cache: Arc<Cache>, rate: f64) -> Broker {
    let mut ov = HashMap::new();
    ov.insert("api.example.test".to_string(), m.addr);
    Broker {
        ext_id: "t.direct".into(),
        ext_version: "1.0.0".into(),
        perms: Permissions {
            network: vec!["api.example.test".into()],
            ..Default::default()
        },
        cache,
        transport: Arc::new(UreqTransport::new(ov)),
        bucket: TokenBucket::new(rate, 50.0),
        gate: Default::default(),
        redactor: Arc::new(Redactor::default()),
        vars: PathVars::default(),
        data_dir: std::env::temp_dir(),
        tuning: BrokerTuning {
            rate_wait: Duration::from_secs(5),
        },
        app_version: "0.0.0".into(),
        children: Default::default(),
        stopping: Default::default(),
        pid_dir: None,
    }
}

#[test]
fn per_host_concurrency_is_two() {
    let m = Mock::start(|_| Resp {
        delay: Duration::from_millis(200),
        ..Resp::ok("x")
    });
    let b = Arc::new(direct_broker(
        &m,
        Arc::new(Cache::open_memory().unwrap()),
        100.0,
    ));
    let ts: Vec<_> = (0..6)
        .map(|_| {
            let b = b.clone();
            std::thread::spawn(move || b.http(&json!({"url": "https://api.example.test/"})).is_ok())
        })
        .collect();
    assert!(ts.into_iter().all(|t| t.join().unwrap()));
    assert!(
        m.max_concurrent.load(std::sync::atomic::Ordering::SeqCst) <= 2,
        "{}",
        m.max_concurrent.load(std::sync::atomic::Ordering::SeqCst)
    );
    assert_eq!(m.count(), 6);
}

#[test]
fn cache_hits_work_offline_and_stale_if_error_never_replaces_a_good_body() {
    let m = Mock::start(|_| Resp::ok("good body"));
    let cache = Arc::new(Cache::open_memory().unwrap());
    let b = direct_broker(&m, cache.clone(), 100.0);
    let req = json!({"url": "https://api.example.test/data", "cache": {"ttl_s": 1}});
    let r = b.http(&req).unwrap();
    assert_eq!(
        (
            r["from_cache"].clone(),
            r["stale"].clone(),
            r["body"].clone()
        ),
        (json!(false), json!(false), json!("good body"))
    );
    // fresh: served from the cache, the server is not asked
    m.down.store(true, std::sync::atomic::Ordering::SeqCst);
    let before = m.count();
    let r = b.http(&req).unwrap();
    assert_eq!(
        (r["from_cache"].clone(), r["stale"].clone()),
        (json!(true), json!(false))
    );
    assert_eq!(m.count(), before);
    // expired and the source is down: the old copy comes back marked stale
    std::thread::sleep(Duration::from_millis(1300));
    let r = b.http(&req).unwrap();
    assert_eq!(
        (
            r["from_cache"].clone(),
            r["stale"].clone(),
            r["body"].clone()
        ),
        (json!(true), json!(true), json!("good body"))
    );
    // stale_if_error = false does not fall back
    let strict = json!({"url": "https://api.example.test/data", "cache": {"ttl_s": 1, "stale_if_error": false}});
    assert_eq!(b.http(&strict).unwrap_err().0, -32004);
    // the server comes back with a 500, an empty 200, a 404: the good copy survives each
    m.down.store(false, std::sync::atomic::Ordering::SeqCst);
    m.set(|_| Resp::status(500, "boom"));
    let r = b.http(&req).unwrap();
    assert_eq!(
        (r["stale"].clone(), r["body"].clone()),
        (json!(true), json!("good body")),
        "5xx falls back to the copy"
    );
    m.set(|_| Resp::ok(""));
    let r = b.http(&req).unwrap();
    assert_eq!(r["body"], "", "an empty answer is what the server said...");
    m.down.store(true, std::sync::atomic::Ordering::SeqCst);
    let r = b.http(&req).unwrap();
    assert_eq!(
        r["body"], "good body",
        "...but it did not replace the good copy"
    );
    m.down.store(false, std::sync::atomic::Ordering::SeqCst);
    m.set(|_| Resp::status(404, "gone"));
    let r = b.http(&req).unwrap();
    assert_eq!(
        r["status"], 404,
        "a 4xx is a real answer and is returned, not hidden by the copy"
    );
    m.down.store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(
        b.http(&req).unwrap()["body"],
        "good body",
        "and the copy is still there"
    );
    // a new good answer replaces it
    m.down.store(false, std::sync::atomic::Ordering::SeqCst);
    m.set(|_| Resp::ok("newer body"));
    assert_eq!(b.http(&req).unwrap()["body"], "newer body");
    // POST is never cached
    let r = b.http(&json!({"url": "https://api.example.test/data", "method": "POST", "cache": {"ttl_s": 100}})).unwrap();
    assert_eq!(r["from_cache"], false);
}

#[test]
fn exec_is_allowlisted_never_a_shell_and_killed_on_timeout() {
    let e = env();
    let work = e.tmp.path().join("work");
    std::fs::create_dir_all(&work).unwrap();
    fake("t.exec").tail(&format!("[permissions]\nspawn = [\"echo\", \"sleep\", \"sh-not-listed-x\", \"cat\", \"false\"]\nfs_read = [\"{}\"]", work.display())).activate(&e);
    fake("t.nospawn").activate(&e);
    let x = |argv: Value, extra: Value| {
        let mut v = json!({"argv": argv});
        v.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        host_call(&e, "t.exec", "host.exec", v)
    };
    let r = x(json!(["echo", "hi", "there"]), json!({}));
    assert_eq!(
        (r["result"]["code"].clone(), r["result"]["stdout"].clone()),
        (json!(0), json!("hi there\n")),
        "{r}"
    );
    // not a shell: metacharacters are plain arguments
    assert_eq!(
        x(
            json!(["echo", "a; touch /tmp/lco-pwned $(id) `id` | cat"]),
            json!({})
        )["result"]["stdout"],
        "a; touch /tmp/lco-pwned $(id) `id` | cat\n"
    );
    assert!(!std::path::Path::new("/tmp/lco-pwned").exists());
    assert_eq!(x(json!(["false"]), json!({}))["result"]["code"], 1);
    // stdin
    assert_eq!(
        x(json!(["cat"]), json!({"stdin": "from stdin"}))["result"]["stdout"],
        "from stdin"
    );
    // allowlist by basename; a path to something else is refused
    assert_eq!(err_code(&x(json!(["ls"]), json!({}))), -32005);
    assert_eq!(err_code(&x(json!(["/bin/ls"]), json!({}))), -32005);
    assert_eq!(err_code(&x(json!([]), json!({}))), -32602);
    assert_eq!(
        err_code(&host_call(
            &e,
            "t.nospawn",
            "host.exec",
            json!({"argv": ["echo", "x"]})
        )),
        -32005
    );
    // option-shaped data is refused when it is not a plain option
    assert_eq!(err_code(&x(json!(["echo", "-x y; rm"]), json!({}))), -32602);
    assert_eq!(
        x(json!(["echo", "-n", "ok"]), json!({}))["result"]["stdout"],
        "ok"
    );
    assert_eq!(
        x(json!(["echo", "--", "-weird thing"]), json!({}))["result"]["code"],
        0,
        "after a bare -- anything goes"
    );
    // cwd must be inside a permitted folder or the data folder
    assert_eq!(
        err_code(&x(json!(["echo", "x"]), json!({"cwd": "/etc"}))),
        -32005
    );
    assert_eq!(
        x(json!(["echo", "x"]), json!({"cwd": work.to_str().unwrap()}))["result"]["code"],
        0
    );
    assert_eq!(
        err_code(&x(
            json!(["echo", "x"]),
            json!({"cwd": format!("{}/../..", work.display())})
        )),
        -32005
    );
    // timeout kills the process
    let t = std::time::Instant::now();
    let r = x(json!(["sleep", "30"]), json!({"timeout_s": 1}));
    assert_eq!(err_code(&r), -32004, "{r}");
    assert!(t.elapsed() < Duration::from_secs(4));
}

#[test]
fn exec_output_is_capped_at_four_mib() {
    let e = env();
    fake("t.exec")
        .tail("[permissions]\nspawn = [\"head\"]")
        .activate(&e);
    let v = e
        .host
        .call("t.exec", "metadata.get", json!({"game": {"key": "g1-0000000000000001", "name": "__call__"}, "cmd": {"method": "host.exec", "summary": true, "params": {"argv": ["head", "-c", "6000000", "/dev/zero"]}}}), None, None)
        .unwrap();
    assert_eq!(v["raw"]["result"]["truncated"], true, "{v}");
    assert_eq!(v["raw"]["result"]["len"], broker::EXEC_CAP);
}

#[test]
fn paths_only_return_what_the_host_knows() {
    let e = env_with(|c| {
        c.known_paths
            .insert("steam_root".into(), vec!["/games/steam".into()]);
        c.known_paths
            .insert("lutris_data".into(), vec!["/a".into(), "/b".into()]);
    });
    fake("t.p")
        .tail("[permissions]\nfs_read = [\"$HOME/.local/share/Steam\"]")
        .activate(&e);
    // without an fs_read entry the call is refused (consent shows "Can read ...")
    fake("t.p0").activate(&e);
    assert_eq!(
        err_code(&host_call(
            &e,
            "t.p0",
            "host.paths",
            json!({"names": ["steam_root"]})
        )),
        -32005
    );
    let r = host_call(
        &e,
        "t.p",
        "host.paths",
        json!({"names": ["steam_root", "lutris_data", "nonsense"]}),
    );
    assert_eq!(
        r["result"],
        json!({"steam_root": "/games/steam", "lutris_data": ["/a", "/b"]})
    );
}

#[test]
fn unknown_host_methods_are_32601_and_private_cache_and_state_work_and_are_limited() {
    let e = env();
    fake("t.kv").activate(&e);
    assert_eq!(
        err_code(&host_call(&e, "t.kv", "host.nope", json!({}))),
        -32601
    );
    assert_eq!(
        err_code(&host_call(
            &e,
            "t.kv",
            "host.lutris.set_category",
            json!({})
        )),
        -32601,
        "reserved for phase 4"
    );
    let r = host_call(
        &e,
        "t.kv",
        "host.cache.set",
        json!({"key": "k", "value": {"a": [1, 2]}}),
    );
    assert!(r.get("result").is_some());
    assert_eq!(
        host_call(&e, "t.kv", "host.cache.get", json!({"key": "k"}))["result"]["value"],
        json!({"a": [1, 2]})
    );
    assert_eq!(
        host_call(&e, "t.kv", "host.cache.get", json!({"key": "missing"}))["result"]["value"],
        Value::Null
    );
    host_call(
        &e,
        "t.kv",
        "host.cache.set",
        json!({"key": "short", "value": 1, "ttl_s": 1}),
    );
    std::thread::sleep(Duration::from_millis(2100));
    assert_eq!(
        host_call(&e, "t.kv", "host.cache.get", json!({"key": "short"}))["result"]["value"],
        Value::Null
    );
    host_call(&e, "t.kv", "host.cache.delete", json!({"key": "k"}));
    assert_eq!(
        host_call(&e, "t.kv", "host.cache.get", json!({"key": "k"}))["result"]["value"],
        Value::Null
    );
    // persistent state with the 64 KiB limit
    host_call(
        &e,
        "t.kv",
        "host.state.set",
        json!({"key": "n", "value": 7}),
    );
    assert_eq!(
        host_call(&e, "t.kv", "host.state.get", json!({"key": "n"}))["result"]["value"],
        7
    );
    let big = host_call(
        &e,
        "t.kv",
        "host.state.set",
        json!({"key": "big", "value": "x".repeat(70_000)}),
    );
    assert_eq!(err_code(&big), -32602);
    // one extension cannot see another's values
    fake("t.kv2").activate(&e);
    assert_eq!(
        host_call(&e, "t.kv2", "host.state.get", json!({"key": "n"}))["result"]["value"],
        Value::Null
    );
    assert_eq!(
        host_call(&e, "t.kv2", "host.cache.get", json!({"key": "short"}))["result"]["value"],
        Value::Null
    );
}

#[test]
fn token_bucket_unit() {
    let b = TokenBucket::new(10.0, 2.0);
    assert!(b.take(Duration::ZERO) && b.take(Duration::ZERO));
    assert!(!b.take(Duration::ZERO), "burst used up");
    assert!(
        b.take(Duration::from_millis(300)),
        "refills at 10 per second"
    );
}

#[test]
fn host_allowlist_unit() {
    let allow = vec![
        "www.protondb.com".to_string(),
        "*.steamstatic.com".to_string(),
    ];
    assert!(broker::host_allowed(&allow, "www.protondb.com"));
    assert!(broker::host_allowed(&allow, "WWW.PROTONDB.COM"));
    assert!(broker::host_allowed(&allow, "cdn.steamstatic.com"));
    assert!(broker::host_allowed(&allow, "a.b.steamstatic.com"));
    assert!(!broker::host_allowed(&allow, "steamstatic.com"));
    assert!(!broker::host_allowed(&allow, "evilsteamstatic.com"));
    assert!(!broker::host_allowed(&allow, "www.protondb.com.evil.net"));
    assert!(!broker::host_allowed(&[], "x"));
}

#[test]
fn base64_roundtrip() {
    for s in [&b""[..], b"a", b"ab", b"abc", b"abcd", &[0, 255, 1, 254, 2]] {
        assert_eq!(broker::b64_decode(&broker::b64_encode(s)).unwrap(), s);
    }
    assert!(broker::b64_decode("a$b").is_none());
}

#[test]
fn http_answers_carry_their_age_and_a_stale_copy_is_noted() {
    let m = Mock::start(|_| Resp::ok("body"));
    let cache = Arc::new(Cache::open_memory().unwrap());
    let b = direct_broker(&m, cache.clone(), 100.0);
    // ttl 2: the entry stays fresh for the second call even when a whole-second tick falls
    // between the two calls (with ttl 1 it could expire first), and is expired after the 2.1 s wait
    let req = json!({"url": "https://api.example.test/age", "cache": {"ttl_s": 2}});
    let r = b.http(&req).unwrap();
    let t0 = r["fetched_at"].as_i64().unwrap();
    assert!(
        t0 > 1_700_000_000 && r["age_s"].as_i64().unwrap() <= 1,
        "{r}"
    );
    assert_eq!(cache.stale_http_count("t.direct"), 0);
    // fresh from the cache: same fetched_at
    let r = b.http(&req).unwrap();
    assert_eq!(
        (r["from_cache"].clone(), r["fetched_at"].as_i64().unwrap()),
        (json!(true), t0)
    );
    // expired, server down: the old copy is handed out, with its age, and counted
    std::thread::sleep(Duration::from_millis(2100));
    m.down.store(true, std::sync::atomic::Ordering::SeqCst);
    let r = b.http(&req).unwrap();
    assert_eq!(r["stale"], true);
    assert_eq!(r["fetched_at"].as_i64().unwrap(), t0);
    assert!(r["age_s"].as_i64().unwrap() >= 2, "{r}");
    assert_eq!(cache.stale_http_count("t.direct"), 1);
}

#[test]
fn a_stale_copy_marks_only_the_call_being_watched() {
    let c = Cache::open_memory().unwrap();
    // handed out while nothing is watched (an action, a library refresh): marks nothing later
    c.note_stale_http("t.a");
    c.begin_stale_watch("t.a");
    assert!(!c.end_stale_watch("t.a"), "an earlier copy must not count");
    // handed out during the watched call
    c.begin_stale_watch("t.a");
    c.note_stale_http("t.a");
    c.note_stale_http("t.b"); // another extension
    assert!(c.end_stale_watch("t.a"));
    // the next watched call starts clean
    c.begin_stale_watch("t.a");
    assert!(!c.end_stale_watch("t.a"));
    c.begin_stale_watch("t.b");
    assert!(!c.end_stale_watch("t.b"), "t.b's copy was before its watch");
}

#[test]
fn an_extension_cannot_pick_an_endless_http_ttl() {
    let m = Mock::start(|_| Resp::ok("body"));
    let cache = Arc::new(Cache::open_memory().unwrap());
    let b = direct_broker(&m, cache.clone(), 100.0);
    let url = "https://api.example.test/ttl";
    b.http(&json!({"url": url, "cache": {"ttl_s": i64::MAX}}))
        .unwrap();
    let key = lco_ext::cache::hash(&["GET", url, ""]);
    let e = cache.http_get("t.direct", &key).unwrap();
    let now = lco_state::now();
    assert!(
        e.expires_at <= now + lco_ext::cache::HTTP_TTL_MAX_S + 5 && e.expires_at > now,
        "{} vs {now}",
        e.expires_at
    );
    // a negative ttl is one second, not "expired in the past" or a panic
    let url2 = "https://api.example.test/ttl2";
    b.http(&json!({"url": url2, "cache": {"ttl_s": i64::MIN}}))
        .unwrap();
    let key = lco_ext::cache::hash(&["GET", url2, ""]);
    let e = cache.http_get("t.direct", &key).unwrap();
    assert!(e.expires_at > e.fetched_at && e.expires_at <= e.fetched_at + 2);
}

#[test]
fn ip_addresses_and_private_names_are_refused() {
    use lco_ext::broker::{Transport, WireReq, is_private_addr};
    let m = Mock::start(|_| Resp::ok("x"));
    let mut b = direct_broker(&m, Arc::new(Cache::open_memory().unwrap()), 100.0);
    // even when the list says so, an IP number is not a name
    b.perms.network = vec!["127.0.0.1".into(), "*.example.test".into()];
    assert_eq!(
        b.http(&json!({"url": "https://127.0.0.1/"})).unwrap_err().0,
        -32005
    );
    assert_eq!(
        b.http(&json!({"url": "https://[::1]/"})).unwrap_err().0,
        -32005
    );
    assert_eq!(m.count(), 0);
    for ip in [
        "127.0.0.1",
        "10.1.2.3",
        "192.168.0.9",
        "172.16.5.5",
        "169.254.1.1",
        "100.64.0.1",
        "0.0.0.0",
        "::1",
        "fe80::1",
        "fd00::1",
        "::ffff:127.0.0.1",
    ] {
        assert!(is_private_addr(ip.parse().unwrap()), "{ip}");
    }
    for ip in ["8.8.8.8", "93.184.216.34", "2606:4700::1111", "172.32.0.1"] {
        assert!(!is_private_addr(ip.parse().unwrap()), "{ip}");
    }
    // the real transport: a name that resolves to this machine is refused before connecting
    let t = UreqTransport::new(HashMap::new());
    let r = t.send(&WireReq {
        method: "GET".into(),
        url: url::Url::parse("https://localhost:9/").unwrap(),
        headers: vec![],
        body: vec![],
        timeout: Duration::from_secs(3),
        max_bytes: 100,
    });
    let e = r.err().expect("localhost must be refused");
    assert!(e.contains("private") || e.contains("local"), "{e}");
}

#[test]
fn credentials_are_dropped_when_a_redirect_changes_the_host() {
    let m = Mock::start(|r| match r.path.as_str() {
        "/cross" => Resp::redirect("https://img.cdn.example.test/img"),
        "/same" => Resp::redirect("/final"),
        "/final" | "/img" => Resp::ok(&format!(
            "{}|{}|{}|{}",
            r.header("host").unwrap_or(""),
            r.header("authorization").unwrap_or("-"),
            r.header("x-api-key").unwrap_or("-"),
            r.header("ocp-apim-subscription-key").unwrap_or("-"),
        )),
        _ => Resp::status(404, "no"),
    });
    let e = net_env(&m);
    fake("t.net").tail(NET).activate(&e);
    let go = |p: &str| {
        host_call(
            &e,
            "t.net",
            "host.http",
            json!({"url": format!("https://api.example.test{p}"),
                   "headers": {"Authorization": "Bearer s3", "X-Api-Key": "k", "Ocp-Apim-Subscription-Key": "sub"},
                   "cache": false}),
        )["result"]["body"]
            .as_str()
            .unwrap_or("")
            .to_string()
    };
    assert_eq!(
        go("/same"),
        "api.example.test|Bearer s3|k|sub",
        "same host keeps them"
    );
    assert_eq!(
        go("/cross"),
        "img.cdn.example.test|-|-|-",
        "another host gets none"
    );
}

#[test]
fn exec_env_is_an_allowlist_and_other_names_are_an_error() {
    let e = env();
    fake("t.envx")
        .tail("[permissions]\nspawn = [\"printenv\"]")
        .activate(&e);
    let x = |env: Value| {
        host_call(
            &e,
            "t.envx",
            "host.exec",
            json!({"argv": ["printenv", "WINEPREFIX"], "env": env}),
        )
    };
    let r = x(json!({"WINEPREFIX": "/pfx", "LANG": "C"}));
    assert_eq!(r["result"]["stdout"], "/pfx\n", "{r}");
    for bad in ["LD_PRELOAD", "PATH", "PYTHONSTARTUP", "SOMETHING"] {
        let r = x(json!({ bad: "x" }));
        assert_eq!(err_code(&r), -32602, "{bad}: {r}");
        assert!(r["error"]["message"].as_str().unwrap().contains(bad), "{r}");
    }
}

// ---- r5-EP-3: host.* calls carry ctx, a cancelled request frees its slots ------------------

#[test]
fn a_cancelled_request_drops_its_host_http_calls_waiting_on_the_limiter() {
    // two calls go out and hold the per-host slots; two wait for them. The request is cancelled
    // while they wait: the waiting ones must never reach the server (without ctx they would).
    let m = Mock::start(|_| Resp {
        delay: Duration::from_millis(1500),
        ..Resp::ok("x")
    });
    let addr = m.addr;
    let e = env_with(move |c| {
        c.net_override.insert("api.example.test".into(), addr);
        // the waiting calls must outlive the cancel, so only the cancel can end their wait
        c.policy.rate_wait = Duration::from_secs(20);
    });
    fake("t.net").tail(NET).activate(&e);
    let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let c2 = cancel.clone();
    let host = e.host.clone();
    let t = std::thread::spawn(move || {
        host.call(
            "t.net",
            "metadata.get",
            json!({"game": {"key": "g1-0000000000000001", "name": "__ctxcall__"}, "cmd": {"method": "host.http", "n": 4, "params": {"url": "https://api.example.test/slow"}}}),
            None,
            Some(&c2),
        )
    });
    assert!(
        wait_until(Duration::from_secs(10), || m.count() == 2),
        "two calls are on the wire"
    );
    cancel.store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(matches!(
        t.join().unwrap(),
        Err(lco_ext::CallError::Cancelled)
    ));
    // the extension (single threaded) sees all four answers once the two on the wire finish
    assert!(
        wait_until(Duration::from_secs(10), || read_data(
            &e,
            "t.net",
            "ctxcall.log"
        )
        .contains("end")),
        "{}\ncount {}; files {:?}",
        read_data(&e, "t.net", "ctxcall.log"),
        m.count(),
        std::fs::read_dir(data_dir(&e, "t.net"))
            .unwrap()
            .map(|d| d.unwrap().file_name())
            .collect::<Vec<_>>()
    );
    let log = read_data(&e, "t.net", "ctxcall.log");
    let mut codes: Vec<&str> = log.lines().filter(|l| *l != "end").collect();
    codes.sort();
    assert_eq!(codes, ["-32800", "-32800", "200", "200"], "{log}");
    assert_eq!(m.count(), 2, "the cancelled calls never reached the server");
}

#[test]
fn a_call_with_a_cancelled_ctx_is_refused_at_once() {
    let m = Mock::start(|_| Resp::ok("x"));
    let b = direct_broker(&m, Arc::new(Cache::open_memory().unwrap()), 100.0);
    let r = b.http_cx(&json!({"url": "https://api.example.test/"}), &|| true);
    assert_eq!(r.unwrap_err().0, -32800);
    assert_eq!(m.count(), 0);
}

#[test]
fn a_cancelled_call_stops_waiting_for_the_rate_limiter() {
    let m = Mock::start(|_| Resp::ok("x"));
    // one token every 2.5 s; drain the burst first
    let b = Arc::new(direct_broker(
        &m,
        Arc::new(Cache::open_memory().unwrap()),
        0.4,
    ));
    while b.bucket.take(Duration::ZERO) {}
    let flag = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let f2 = flag.clone();
    let b2 = b.clone();
    let started = std::time::Instant::now();
    let t = std::thread::spawn(move || {
        b2.http_cx(&json!({"url": "https://api.example.test/x"}), &|| {
            f2.load(std::sync::atomic::Ordering::SeqCst)
        })
    });
    std::thread::sleep(Duration::from_millis(200));
    flag.store(true, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(t.join().unwrap().unwrap_err().0, -32800);
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "{:?}",
        started.elapsed()
    );
}

#[test]
fn a_cancelled_request_kills_its_host_exec_child() {
    let e = env();
    fake("t.exec")
        .tail("[permissions]\nspawn = [\"sleep\"]")
        .activate(&e);
    let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let c2 = cancel.clone();
    let host = e.host.clone();
    let t = std::thread::spawn(move || {
        host.call(
            "t.exec",
            "metadata.get",
            json!({"game": {"key": "g1-0000000000000001", "name": "__ctxcall__"}, "cmd": {"method": "host.exec", "n": 1, "params": {"argv": ["sleep", "60"], "timeout_s": 120}}}),
            None,
            Some(&c2),
        )
    });
    std::thread::sleep(Duration::from_millis(300));
    cancel.store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(matches!(
        t.join().unwrap(),
        Err(lco_ext::CallError::Cancelled)
    ));
    assert!(
        wait_until(Duration::from_secs(5), || read_data(
            &e,
            "t.exec",
            "ctxcall.log"
        )
        .contains("end")),
        "the sleep child was not killed: {}",
        read_data(&e, "t.exec", "ctxcall.log")
    );
    assert_eq!(
        read_data(&e, "t.exec", "ctxcall.log").lines().next(),
        Some("-32800")
    );
}

#[test]
fn a_cached_get_depends_on_its_body_and_respects_max_bytes() {
    // r2a-xd1-9
    let m = Mock::start(|r| Resp::ok(&format!("answer for {}", String::from_utf8_lossy(&r.body))));
    let cache = Arc::new(Cache::open_memory().unwrap());
    let b = direct_broker(&m, cache, 100.0);
    let ask = |body: &str, max: Option<u64>| {
        let mut p = json!({"url": "https://api.example.test/search", "method": "GET", "body": body, "cache": {"ttl_s": 600}});
        if let Some(m) = max {
            p["max_bytes"] = json!(m);
        }
        b.http(&p)
    };
    let a = ask("game one", None).unwrap();
    let c = ask("game two", None).unwrap();
    assert_ne!(a["body"], c["body"], "two bodies, two answers");
    assert_eq!(m.count(), 2);
    assert_eq!(ask("game one", None).unwrap()["from_cache"], json!(true));
    // a saved body longer than the caller's max_bytes is not handed out
    let r = ask("game one", Some(5));
    assert!(
        r.is_err(),
        "a cached body over max_bytes was returned: {r:?}"
    );
}

#[test]
fn nat64_6to4_and_reserved_ranges_are_private_and_odd_ports_are_refused() {
    use lco_ext::broker::is_private_addr;
    // r2a-xd1-10
    for ip in [
        "64:ff9b::7f00:1", // NAT64 of 127.0.0.1
        "64:ff9b::c0a8:1", // NAT64 of 192.168.0.1
        "2002:7f00:1::1",  // 6to4 of 127.0.0.1
        "2002:c0a8:1::1",  // 6to4 of 192.168.0.1
        "64:ff9b:1::1",
        "198.18.0.1",
        "198.19.255.255",
        "192.0.0.8",
        "240.0.0.1",
        "255.255.255.255",
        "2001:db8::1",
        "::7f00:1",
    ] {
        assert!(is_private_addr(ip.parse().unwrap()), "{ip}");
    }
    // a public address inside the same wrappers stays public
    for ip in [
        "64:ff9b::808:808",
        "2002:808:808::1",
        "198.17.0.1",
        "223.255.255.1",
    ] {
        assert!(!is_private_addr(ip.parse().unwrap()), "{ip}");
    }
    let m = Mock::start(|_| Resp::ok("x"));
    let b = direct_broker(&m, Arc::new(Cache::open_memory().unwrap()), 100.0);
    for port in [22, 25, 5432, 8080] {
        let r = b.http(&json!({"url": format!("https://api.example.test:{port}/")}));
        assert_eq!(r.unwrap_err().0, -32005, "port {port}");
    }
    assert_eq!(m.count(), 0);
}
