//! Protocol fuzz: bad JSON, oversize lines, unknown methods, floods, cancel. No extension
//! process: two ends of a socket pair stand in for the pipes.

use lco_ext::rpc::{self, Incoming, Rpc, RpcError};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

struct H {
    seen: Mutex<Vec<(String, Value)>>,
    slow: bool,
    active: AtomicUsize,
    max_active: AtomicUsize,
}

impl H {
    fn new(slow: bool) -> Arc<H> {
        Arc::new(H {
            seen: Mutex::new(vec![]),
            slow,
            active: AtomicUsize::new(0),
            max_active: AtomicUsize::new(0),
        })
    }
}

impl Incoming for H {
    fn request(&self, method: &str, params: Value) -> Result<Value, (i64, String, Option<Value>)> {
        if self.slow {
            let n = self.active.fetch_add(1, Ordering::SeqCst) + 1;
            self.max_active.fetch_max(n, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(300));
            self.active.fetch_sub(1, Ordering::SeqCst);
        }
        self.seen.lock().unwrap().push((method.to_string(), params));
        match method {
            "host.echo" => Ok(json!({"ok": true})),
            _ => Err((-32601, format!("method not found: {method}"), None)),
        }
    }
    fn notification(&self, method: &str, params: Value) {
        self.seen.lock().unwrap().push((method.to_string(), params));
    }
}

struct Pair {
    rpc: Rpc,
    /// the "extension" side
    peer_w: UnixStream,
    peer_r: BufReader<UnixStream>,
    dead: mpsc::Receiver<String>,
}

fn pair(h: Arc<H>) -> Pair {
    let (host_a, peer_a) = UnixStream::pair().unwrap(); // host reads from host_a (peer writes peer_a)
    let (host_b, peer_b) = UnixStream::pair().unwrap(); // host writes to host_b (peer reads peer_b)
    let (tx, rx) = mpsc::channel();
    let rpc = Rpc::start(
        host_a,
        host_b,
        h,
        Box::new(move |r| {
            let _ = tx.send(r);
        }),
    );
    peer_b
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    Pair {
        rpc,
        peer_w: peer_a,
        peer_r: BufReader::new(peer_b),
        dead: rx,
    }
}

impl Pair {
    fn send_line(&mut self, s: &str) {
        self.peer_w.write_all(s.as_bytes()).unwrap();
        self.peer_w.write_all(b"\n").unwrap();
    }
    fn recv(&mut self) -> Value {
        let mut l = String::new();
        self.peer_r.read_line(&mut l).unwrap();
        serde_json::from_str(&l).unwrap()
    }
}

#[test]
fn request_response_roundtrip_and_error_and_out_of_order() {
    let mut p = pair(H::new(false));
    let rpc = p.rpc.clone();
    let t = std::thread::spawn(move || rpc.call("a", json!({"x": 1}), Duration::from_secs(5)));
    let req = p.recv();
    assert_eq!(req["method"], "a");
    assert_eq!(req["jsonrpc"], "2.0");
    let id = req["id"].clone();
    p.send_line(&json!({"jsonrpc":"2.0","id":id,"result":{"y":2}}).to_string());
    assert_eq!(t.join().unwrap().unwrap(), json!({"y": 2}));
    // two in flight, answered in reverse order
    let (r1, r2) = (p.rpc.clone(), p.rpc.clone());
    let t1 = std::thread::spawn(move || r1.call("one", json!({}), Duration::from_secs(5)));
    let q1 = p.recv();
    let t2 = std::thread::spawn(move || r2.call("two", json!({}), Duration::from_secs(5)));
    let q2 = p.recv();
    p.send_line(&json!({"jsonrpc":"2.0","id":q2["id"],"error":{"code":-32001,"message":"nope","data":{"hint":"h"}}}).to_string());
    p.send_line(&json!({"jsonrpc":"2.0","id":q1["id"],"result":"first"}).to_string());
    assert_eq!(t1.join().unwrap().unwrap(), json!("first"));
    match t2.join().unwrap() {
        Err(RpcError::Remote {
            code,
            message,
            data,
        }) => {
            assert_eq!((code, message.as_str()), (-32001, "nope"));
            assert_eq!(data.unwrap()["hint"], "h");
        }
        o => panic!("{o:?}"),
    }
}

#[test]
fn bad_json_and_non_rpc_lines_are_ignored_until_twenty_a_minute() {
    let mut p = pair(H::new(false));
    // a deterministic mix of garbage: invalid JSON, invalid UTF-8, arrays, numbers, wrong version, no method
    let junk: Vec<Vec<u8>> = vec![
        b"{not json".to_vec(),
        b"[1,2,3]".to_vec(),
        b"42".to_vec(),
        b"null".to_vec(),
        b"\"string\"".to_vec(),
        vec![0xff, 0xfe, 0xfd, b'{'],
        br#"{"jsonrpc":"1.0","method":"x"}"#.to_vec(),
        br#"{"method":"x"}"#.to_vec(),
        br#"{"jsonrpc":"2.0"}"#.to_vec(),
        br#"{"jsonrpc":"2.0","id":1}"#.to_vec(),
        br#"{"jsonrpc":"2.0","method":5}"#.to_vec(),
        br#"[{"jsonrpc":"2.0","method":"batch"}]"#.to_vec(),
    ];
    for j in &junk {
        p.peer_w.write_all(j).unwrap();
        p.peer_w.write_all(b"\n").unwrap();
    }
    // empty lines are not counted
    p.peer_w.write_all(b"\n\n\n").unwrap();
    // still alive and serving
    let rpc = p.rpc.clone();
    let t = std::thread::spawn(move || rpc.call("ping", json!({}), Duration::from_secs(5)));
    let q = p.recv();
    p.send_line(&json!({"jsonrpc":"2.0","id":q["id"],"result":"pong"}).to_string());
    assert_eq!(t.join().unwrap().unwrap(), json!("pong"));
    assert_eq!(p.rpc.bad_line_count(), junk.len());
    assert!(!p.rpc.is_dead());
    // push it over 20 in the window
    // the host ends the connection while these are still being written (the 9th is the 21st bad
    // line), so a broken pipe on the last ones is the expected end, not a test failure
    for _ in 0..10 {
        if p.peer_w.write_all(b"garbage\n").is_err() {
            break;
        }
    }
    let reason = p
        .dead
        .recv_timeout(Duration::from_secs(5))
        .expect("connection ends");
    assert!(reason.contains("20 lines"), "{reason}");
    assert!(p.rpc.is_dead());
    assert!(matches!(
        p.rpc.call("x", json!({}), Duration::from_secs(1)),
        Err(RpcError::Closed(_))
    ));
}

#[test]
fn pseudo_random_byte_lines_never_panic_and_end_the_connection_cleanly() {
    let mut p = pair(H::new(false));
    let mut x: u64 = 0x9E3779B97F4A7C15;
    let mut next = || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    for _ in 0..400 {
        let n = (next() % 300) as usize;
        let mut line: Vec<u8> = (0..n).map(|_| (next() & 0xff) as u8).collect();
        line.retain(|b| *b != b'\n');
        if p.peer_w.write_all(&line).is_err() || p.peer_w.write_all(b"\n").is_err() {
            break; // the host already closed
        }
    }
    let reason = p.dead.recv_timeout(Duration::from_secs(5)).expect("ends");
    assert!(reason.contains("not JSON-RPC"), "{reason}");
}

#[test]
fn line_over_four_mib_ends_the_connection_and_just_under_is_fine() {
    let mut p = pair(H::new(false));
    // a valid request with a 3.5 MiB parameter is accepted
    let big = "a".repeat(3_500_000);
    let line =
        json!({"jsonrpc":"2.0","id":1,"method":"host.echo","params":{"pad":big}}).to_string();
    assert!(line.len() < rpc::MAX_LINE);
    p.send_line(&line);
    let r = p.recv();
    assert_eq!(r["result"]["ok"], true);
    // one byte over the cap
    let over = "b".repeat(rpc::MAX_LINE + 1);
    let mut w = p.peer_w.try_clone().unwrap();
    std::thread::spawn(move || {
        let _ = w.write_all(over.as_bytes());
        let _ = w.write_all(b"\n");
    });
    let reason = p.dead.recv_timeout(Duration::from_secs(10)).expect("ends");
    assert!(reason.contains("4 MiB"), "{reason}");
}

#[test]
fn unknown_methods_get_32601_unknown_notifications_and_stray_responses_are_ignored() {
    let h = H::new(false);
    let mut p = pair(h.clone());
    p.send_line(&json!({"jsonrpc":"2.0","id":"abc","method":"host.nope","params":{}}).to_string());
    let r = p.recv();
    assert_eq!(r["id"], "abc");
    assert_eq!(r["error"]["code"], -32601);
    p.send_line(
        &json!({"jsonrpc":"2.0","method":"host.future_thing","params":{"a":1}}).to_string(),
    );
    p.send_line(&json!({"jsonrpc":"2.0","id":9999,"result":"for nobody"}).to_string());
    p.send_line(&json!({"jsonrpc":"2.0","id":"str","result":"for nobody"}).to_string());
    p.send_line(&json!({"jsonrpc":"2.0","id":null,"method":"host.null_id"}).to_string());
    // alive and still answering
    p.send_line(&json!({"jsonrpc":"2.0","id":2,"method":"host.echo"}).to_string());
    let r = p.recv();
    assert_eq!(r["id"], 2);
    assert_eq!(r["result"]["ok"], true);
    assert!(!p.rpc.is_dead());
    let seen = h.seen.lock().unwrap();
    assert!(seen.iter().any(|(m, _)| m == "host.future_thing"));
}

#[test]
fn timeout_sends_cancel_and_a_late_response_is_dropped() {
    let mut p = pair(H::new(false));
    let rpc = p.rpc.clone();
    let t = std::thread::spawn(move || rpc.call("slow", json!({}), Duration::from_millis(200)));
    let q = p.recv();
    assert_eq!(t.join().unwrap(), Err(RpcError::Timeout));
    let c = p.recv();
    assert_eq!(c["method"], "$/cancel");
    assert_eq!(c["params"]["id"], q["id"]);
    assert!(c.get("id").is_none(), "cancel is a notification");
    // the late answer changes nothing
    p.send_line(&json!({"jsonrpc":"2.0","id":q["id"],"result":"late"}).to_string());
    assert!(!p.rpc.is_dead());
}

#[test]
fn cancel_flag_ends_the_wait_early() {
    let mut p = pair(H::new(false));
    let flag = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (rpc, f2) = (p.rpc.clone(), flag.clone());
    let t = std::thread::spawn(move || {
        rpc.call_cancellable("slow", json!({}), Duration::from_secs(30), Some(&f2))
    });
    let _ = p.recv();
    std::thread::sleep(Duration::from_millis(100));
    flag.store(true, Ordering::SeqCst);
    assert_eq!(t.join().unwrap(), Err(RpcError::Cancelled));
    assert_eq!(p.recv()["method"], "$/cancel");
}

#[test]
fn closing_the_stream_fails_everything_in_flight() {
    let p = pair(H::new(false));
    let rpc = p.rpc.clone();
    let t = std::thread::spawn(move || rpc.call("x", json!({}), Duration::from_secs(10)));
    std::thread::sleep(Duration::from_millis(100));
    drop(p.peer_w); // the extension exited
    match t.join().unwrap() {
        Err(RpcError::Closed(r)) => assert!(r.contains("closed its output"), "{r}"),
        o => panic!("{o:?}"),
    }
}

#[test]
fn too_many_requests_in_flight_are_refused_not_queued() {
    let h = H::new(true);
    let mut p = pair(h.clone());
    for i in 0..(rpc::MAX_INCOMING + 6) {
        p.send_line(&json!({"jsonrpc":"2.0","id":i,"method":"host.echo"}).to_string());
    }
    let mut ok = 0;
    let mut busy = 0;
    for _ in 0..(rpc::MAX_INCOMING + 6) {
        let r = p.recv();
        if r.get("result").is_some() {
            ok += 1;
        } else if r["error"]["code"] == -32603 {
            busy += 1;
        }
    }
    assert_eq!(ok, rpc::MAX_INCOMING);
    assert_eq!(busy, 6);
    assert!(h.max_active.load(Ordering::SeqCst) <= rpc::MAX_INCOMING);
}

#[test]
fn flooding_stdout_ends_the_connection() {
    let p = pair(H::new(false));
    let mut w = p.peer_w.try_clone().unwrap();
    let pad = "z".repeat(1_000_000);
    let line =
        format!("{{\"jsonrpc\":\"2.0\",\"method\":\"x.noop\",\"params\":{{\"pad\":\"{pad}\"}}}}\n");
    let writer = std::thread::spawn(move || {
        for _ in 0..80 {
            if w.write_all(line.as_bytes()).is_err() {
                return;
            }
        }
    });
    let reason = p.dead.recv_timeout(Duration::from_secs(20)).expect("ends");
    assert!(reason.contains("flooding"), "{reason}");
    drop(p);
    let _ = writer.join();
}

#[test]
fn read_line_capped_unit() {
    let mut buf = vec![];
    let mut r = BufReader::new(&b"abc\ndef"[..]);
    assert_eq!(
        rpc::read_line_capped(&mut r, &mut buf, 10).unwrap(),
        Ok(Some(3))
    );
    assert_eq!(buf, b"abc");
    assert_eq!(
        rpc::read_line_capped(&mut r, &mut buf, 10).unwrap(),
        Ok(Some(3)),
        "a last line without newline"
    );
    assert_eq!(
        rpc::read_line_capped(&mut r, &mut buf, 10).unwrap(),
        Ok(None)
    );
    let mut r = BufReader::new(&b"0123456789ab\n"[..]);
    assert!(
        rpc::read_line_capped(&mut r, &mut buf, 10)
            .unwrap()
            .is_err()
    );
    // exactly at the cap is fine
    let mut r = BufReader::new(&b"0123456789\n"[..]);
    assert_eq!(
        rpc::read_line_capped(&mut r, &mut buf, 10).unwrap(),
        Ok(Some(10))
    );
    let _ = r.read(&mut [0u8; 1]);
}

/// xorshift: the same seed always gives the same run
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

fn nested(r: &mut Rng, depth: usize) -> Value {
    match (depth, r.below(6)) {
        (0, _) | (_, 0) => json!(r.next() as i64),
        (_, 1) => json!("x".repeat(r.below(200))),
        (_, 2) => Value::Array((0..r.below(4)).map(|_| nested(r, depth - 1)).collect()),
        (_, 3) => {
            let mut m = serde_json::Map::new();
            for i in 0..r.below(4) {
                m.insert(format!("k{i}"), nested(r, depth - 1));
            }
            Value::Object(m)
        }
        (_, 4) => Value::Null,
        _ => json!(r.next() as f64 * 1e300),
    }
}

/// A valid request, notification or response with random nested content and odd ids.
fn valid_message(r: &mut Rng) -> String {
    let ids = [
        json!(1),
        json!(u64::MAX),
        json!(i64::MIN),
        json!("a-string-id"),
        json!(1.5),
        json!(null),
        json!([1]),
        json!({"a": 1}),
    ];
    let id = ids[r.below(ids.len())].clone();
    let params = nested(r, 6);
    match r.below(4) {
        0 => json!({"jsonrpc":"2.0","id":id,"method":"host.echo","params":params}),
        1 => json!({"jsonrpc":"2.0","method":"host.toast","params":params}),
        2 => json!({"jsonrpc":"2.0","id":id,"result":params}),
        _ => json!({"jsonrpc":"2.0","id":id,"error":{"code":r.next() as i64,"message":params}}),
    }
    .to_string()
}

fn mutate(r: &mut Rng, s: &str) -> Vec<u8> {
    let mut b = s.as_bytes().to_vec();
    for _ in 0..1 + r.below(3) {
        if b.is_empty() {
            break;
        }
        let i = r.below(b.len());
        match r.below(5) {
            0 => b[i] = r.next() as u8,
            1 => b.truncate(i),
            2 => {
                b.insert(i, b"[{\"}],:"[r.below(7)]);
            }
            3 => {
                let n = r.below(2000);
                let deep = "[".repeat(n);
                b.splice(i..i, deep.bytes());
            }
            _ => {
                b.remove(i);
            }
        }
    }
    b.retain(|c| *c != b'\n');
    b
}

#[test]
fn seeded_random_mutations_never_panic_or_stall_the_reader() {
    let mut r = Rng(0x9E37_79B9_7F4A_7C15);
    let mut sent = 0usize;
    for batch in 0..60 {
        let mut p = pair(H::new(false));
        for _ in 0..50 {
            let m = valid_message(&mut r);
            let line = if r.below(3) == 0 {
                m.into_bytes()
            } else {
                mutate(&mut r, &m)
            };
            // a closed connection (too many bad lines) is allowed; stop sending then
            if p.peer_w.write_all(&line).is_err() || p.peer_w.write_all(b"\n").is_err() {
                break;
            }
            sent += 1;
        }
        // the reader is alive and sane: a valid request gets its answer, or it closed cleanly
        let _ = p.peer_w.write_all(
            b"{\"jsonrpc\":\"2.0\",\"id\":\"sentinel\",\"method\":\"host.echo\",\"params\":{}}\n",
        );
        let mut got_answer = false;
        let end = std::time::Instant::now() + Duration::from_secs(5);
        while std::time::Instant::now() < end {
            if p.dead.try_recv().is_ok() {
                got_answer = true; // closed with a reason: a clean end
                break;
            }
            let mut l = String::new();
            p.peer_r
                .get_ref()
                .set_read_timeout(Some(Duration::from_millis(100)))
                .unwrap();
            match p.peer_r.read_line(&mut l) {
                Ok(0) => {
                    got_answer = true; // the host closed its side
                    break;
                }
                Ok(_) if l.contains("sentinel") => {
                    got_answer = true;
                    break;
                }
                _ => {}
            }
        }
        assert!(
            got_answer,
            "batch {batch}: the reader stalled or died without a reason"
        );
    }
    assert!(sent >= 2000, "only {sent} messages were sent");
}

/// Structure-aware case: every line is valid JSON of the right outer shape with one field of the
/// wrong type or meaning. None may complete the waiting call, kill the connection or stall it.
#[test]
fn well_formed_json_with_wrong_field_types_is_ignored_or_answered_and_the_call_still_completes() {
    let mut p = pair(H::new(false));
    let rpc = p.rpc.clone();
    let t = std::thread::spawn(move || rpc.call("a", json!({}), Duration::from_secs(10)));
    let req = p.recv();
    let id = req["id"].clone();
    let n = id.as_i64().unwrap();
    let wrong: Vec<Value> = vec![
        json!({"jsonrpc":"1.0","id":id,"result":"bad"}),
        json!({"jsonrpc":2,"id":id,"result":"bad"}),
        json!({"jsonrpc":"2.0","id":n.to_string(),"result":"bad"}),
        json!({"jsonrpc":"2.0","id":n as f64,"result":"bad"}),
        json!({"jsonrpc":"2.0","id":id}),
        json!({"jsonrpc":"2.0","id":[id],"result":"bad"}),
        json!({"jsonrpc":"2.0","id":id,"method":5,"result":"bad"}),
        json!({"jsonrpc":"2.0","id":id,"method":null,"result":"bad"}),
        json!({"jsonrpc":"2.0","id":null,"result":"bad"}),
    ];
    for w in &wrong {
        p.send_line(&w.to_string());
    }
    // the right outer shape, odd inner values: answered or ignored, never a panic
    p.send_line(r#"{"jsonrpc":"2.0","id":9223372036854775808,"result":"overflow"}"#);
    p.send_line(
        r#"{"jsonrpc":"2.0","id":{"a":[1,2]},"method":"host.echo","params":"not an object"}"#,
    );
    p.send_line(r#"{"jsonrpc":"2.0","method":"host.toast","params":"x"}"#);
    p.send_line(r#"{"jsonrpc":"2.0","id":-1,"error":"not an object"}"#);
    // the real answer still reaches the waiting call
    p.send_line(&json!({"jsonrpc":"2.0","id":id,"result":"good"}).to_string());
    assert_eq!(t.join().unwrap().unwrap(), json!("good"));
    // the host answered the one real request among them (object id, echoed back as it was)
    // each incoming request is answered on its own thread, so the order of the answers is not
    // defined: read until both are seen (the read timeout bounds a missing one)
    p.peer_r
        .get_ref()
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    p.send_line(r#"{"jsonrpc":"2.0","id":"sentinel","method":"host.echo","params":{}}"#);
    let (mut saw_echo, mut saw_sentinel) = (false, false);
    while !(saw_echo && saw_sentinel) {
        let m = p.recv();
        if m["id"] == json!({"a":[1,2]}) {
            assert_eq!(m["result"], json!({"ok": true}));
            saw_echo = true;
        }
        if m["id"] == "sentinel" {
            assert_eq!(m["result"], json!({"ok": true}));
            saw_sentinel = true;
        }
    }
    assert!(!p.rpc.is_dead());
    assert!(p.dead.try_recv().is_err());
}

#[test]
fn an_extension_that_never_reads_its_input_ends_the_connection_not_the_host_memory() {
    // r24-RE-2: the writer queue was unbounded
    let p = pair(H::new(false));
    // a short stall time: nothing is read for longer than that once the queue is long
    p.rpc.set_stall(Duration::ZERO);
    let blob = "x".repeat(256 * 1024);
    let mut sent = 0usize;
    for _ in 0..400 {
        if p.rpc.is_dead() {
            break;
        }
        p.rpc.notify("host.fill", json!({"blob": blob}));
        sent += blob.len();
    }
    let reason = p
        .rpc
        .dead_reason()
        .expect("the flood must end the connection");
    assert!(reason.contains("does not read its input"), "{reason}");
    assert!(
        sent < rpc::MAX_QUEUED_BYTES + 4 * 1024 * 1024,
        "stopped at {sent} bytes"
    );
}

/// r2b-ext-1-7: four 16 MiB answers finish together and queue more than 64 MiB while the
/// extension is still reading the first. That is a slow reader, not a dead one: the connection
/// ends only when nothing was written for the stall time as well.
#[test]
fn a_long_queue_ends_the_connection_only_when_the_extension_has_also_stopped_reading() {
    let p = pair(H::new(false));
    let blob = "x".repeat(256 * 1024);
    // 80 MiB queued at once: past the old cap, inside the stall time
    for _ in 0..320 {
        p.rpc.notify("host.fill", json!({"blob": blob}));
    }
    assert!(
        !p.rpc.is_dead(),
        "80 MiB waiting for a reader that has not stalled for long: {:?}",
        p.rpc.dead_reason()
    );
    // the extension reads nothing for the stall time: now a further line ends it
    p.rpc.set_stall(Duration::from_millis(200));
    std::thread::sleep(Duration::from_millis(300));
    p.rpc.notify("host.fill", json!({"blob": blob}));
    let reason = p
        .rpc
        .dead_reason()
        .expect("a stalled reader ends the connection");
    assert!(reason.contains("does not read its input"), "{reason}");
}
