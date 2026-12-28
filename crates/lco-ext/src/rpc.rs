//! JSON-RPC 2.0 over a pair of byte streams, one JSON object per line (protocol.md section 3).
//!
//! One reader and one writer thread per connection. Lines over [`MAX_LINE`] bytes, more than
//! [`BAD_LINES_PER_MIN`] unparsable lines in a minute, or more than [`FLOOD_BYTES_PER_MIN`]
//! bytes a minute end the connection (the supervisor then kills the process group). Requests
//! from the other side run on short-lived worker threads (at most [`MAX_INCOMING`] at once),
//! so a slow `host.http` never blocks responses.

use serde_json::{Value, json};
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const MAX_LINE: usize = 4 * 1024 * 1024;
pub const BAD_LINES_PER_MIN: usize = 20;
pub const FLOOD_BYTES_PER_MIN: u64 = 64 * 1024 * 1024;
pub const MAX_INCOMING: usize = 16;
/// Bytes that may wait for the writer. An extension that does not read its stdin lets this
/// grow; above it the connection ends and the supervisor kills the process group. A 16 MiB
/// `host.http` body with its JSON escapes is one line of more than 20 MiB, so the cap is well
/// above a single answer.
pub const MAX_QUEUED_BYTES: usize = 64 * 1024 * 1024;
/// Above [`MAX_QUEUED_BYTES`] the connection is ended only when the extension has also stopped
/// reading for this long (a slow reader of several big answers is not a dead one, r2b-ext-1-7).
pub const QUEUE_STALL: std::time::Duration = std::time::Duration::from_secs(30);
/// Whatever the reader does, this much waiting to be written ends the connection.
pub const HARD_QUEUED_BYTES: usize = 4 * MAX_QUEUED_BYTES;

#[derive(Debug, Clone, PartialEq)]
pub enum RpcError {
    /// The other side answered with an error object.
    Remote {
        code: i64,
        message: String,
        data: Option<Value>,
    },
    /// No answer in time; `$/cancel` was sent.
    Timeout,
    /// The caller cancelled; `$/cancel` was sent.
    Cancelled,
    /// The connection is closed (process exited, protocol violation, flood).
    Closed(String),
}

impl std::fmt::Display for RpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RpcError::Remote { code, message, .. } => write!(f, "error {code}: {message}"),
            RpcError::Timeout => write!(f, "timed out"),
            RpcError::Cancelled => write!(f, "cancelled"),
            RpcError::Closed(r) => write!(f, "connection closed: {r}"),
        }
    }
}

/// What the host does with requests and notifications that come from the extension.
pub trait Incoming: Send + Sync + 'static {
    /// Answer a request. `Err((code, message, data))` becomes an error response.
    fn request(&self, method: &str, params: Value) -> Result<Value, (i64, String, Option<Value>)>;
    fn notification(&self, method: &str, params: Value);
    /// Like `request`, with a view of which of the host's own requests were cancelled. The
    /// default ignores it.
    fn request_cx(
        &self,
        method: &str,
        params: Value,
        _cx: &CancelView,
    ) -> Result<Value, (i64, String, Option<Value>)> {
        self.request(method, params)
    }
}

/// Which requests the host sent to the extension were cancelled or timed out. A `host.*` call
/// that carries `ctx` (the id of the request the extension is working on) asks this.
#[derive(Clone)]
pub struct CancelView {
    sh: Arc<Shared>,
}

impl CancelView {
    pub fn is_cancelled(&self, id: i64) -> bool {
        self.sh.cancelled.lock().unwrap().contains(&id)
    }
}

/// How many cancelled request ids are kept.
const KEEP_CANCELLED: usize = 1024;

enum Out {
    Line(String),
    Close,
}

/// Runs once when the connection ends.
pub type DeathCallback = Box<dyn FnOnce(String) + Send>;

type Pending = Arc<Mutex<HashMap<i64, Sender<Result<Value, RpcError>>>>>;

struct Shared {
    pending: Pending,
    dead: Mutex<Option<String>>,
    next_id: AtomicI64,
    tx: Mutex<Sender<Out>>,
    /// bytes handed to the writer thread and not written yet
    queued: AtomicUsize,
    /// when the writer last finished a write (or the queue last went from empty to not empty)
    last_write: Mutex<std::time::Instant>,
    /// how long nothing may be written before a queue past [`MAX_QUEUED_BYTES`] ends the connection
    stall_ms: AtomicU64,
    incoming_active: AtomicUsize,
    on_dead: Mutex<Option<DeathCallback>>,
    bad_lines: AtomicUsize,
    lines_in: AtomicUsize,
    /// ids of requests we abandoned (cancelled or timed out), newest last
    cancelled: Mutex<VecDeque<i64>>,
    /// Abandoned requests the extension has not answered yet (an answer, an error or the end
    /// of the connection removes the id). The host keeps the request's slot until then.
    owed: Mutex<HashSet<i64>>,
}

impl Shared {
    fn mark_dead(&self, reason: String) {
        {
            let mut d = self.dead.lock().unwrap();
            if d.is_some() {
                return;
            }
            *d = Some(reason.clone());
        }
        // nothing is owed on a closed connection
        self.owed.lock().unwrap().clear();
        // fail everything in flight
        let pend: Vec<_> = self.pending.lock().unwrap().drain().collect();
        for (_, s) in pend {
            let _ = s.send(Err(RpcError::Closed(reason.clone())));
        }
        let _ = self.tx.lock().unwrap().send(Out::Close);
        // take the callback out first: it may call close_silently, which locks it again
        let cb = self.on_dead.lock().unwrap().take();
        if let Some(f) = cb {
            f(reason);
        }
    }
    fn send_value(&self, v: &Value) {
        let mut s = v.to_string();
        s.push('\n');
        let n = s.len();
        let before = self.queued.fetch_add(n, Ordering::SeqCst);
        if before == 0 {
            *self.last_write.lock().unwrap() = std::time::Instant::now();
        }
        let total = before + n;
        let stalled = self.last_write.lock().unwrap().elapsed()
            >= std::time::Duration::from_millis(self.stall_ms.load(Ordering::SeqCst));
        if total > HARD_QUEUED_BYTES || (total > MAX_QUEUED_BYTES && stalled) {
            self.queued.fetch_sub(n, Ordering::SeqCst);
            self.mark_dead(
                "the extension does not read its input (too much waits to be written)".into(),
            );
            return;
        }
        let _ = self.tx.lock().unwrap().send(Out::Line(s));
    }
}

/// One live connection.
#[derive(Clone)]
pub struct Rpc {
    sh: Arc<Shared>,
}

/// Read one line of at most `cap` bytes. `Ok(None)` is end of stream, `Err(n)` means the line
/// is longer than the cap (the stream is not usable after that).
pub fn read_line_capped<R: BufRead>(
    r: &mut R,
    buf: &mut Vec<u8>,
    cap: usize,
) -> std::io::Result<Result<Option<usize>, usize>> {
    buf.clear();
    loop {
        let chunk = r.fill_buf()?;
        if chunk.is_empty() {
            return Ok(Ok(if buf.is_empty() {
                None
            } else {
                Some(buf.len())
            }));
        }
        match chunk.iter().position(|&b| b == b'\n') {
            Some(i) => {
                if buf.len() + i > cap {
                    return Ok(Err(buf.len() + i));
                }
                buf.extend_from_slice(&chunk[..i]);
                r.consume(i + 1);
                return Ok(Ok(Some(buf.len())));
            }
            None => {
                let n = chunk.len();
                if buf.len() + n > cap {
                    return Ok(Err(buf.len() + n));
                }
                buf.extend_from_slice(chunk);
                r.consume(n);
            }
        }
    }
}

impl Rpc {
    /// Start the reader and writer threads. `on_dead` runs once, on whichever thread notices.
    pub fn start<R, W>(
        reader: R,
        mut writer: W,
        handler: Arc<dyn Incoming>,
        on_dead: Box<dyn FnOnce(String) + Send>,
    ) -> Rpc
    where
        R: Read + Send + 'static,
        W: Write + Send + 'static,
    {
        let (tx, rx): (Sender<Out>, Receiver<Out>) = channel();
        let sh = Arc::new(Shared {
            pending: Arc::new(Mutex::new(HashMap::new())),
            dead: Mutex::new(None),
            next_id: AtomicI64::new(1),
            tx: Mutex::new(tx),
            queued: AtomicUsize::new(0),
            last_write: Mutex::new(std::time::Instant::now()),
            stall_ms: AtomicU64::new(QUEUE_STALL.as_millis() as u64),
            incoming_active: AtomicUsize::new(0),
            on_dead: Mutex::new(Some(on_dead)),
            bad_lines: AtomicUsize::new(0),
            lines_in: AtomicUsize::new(0),
            cancelled: Mutex::new(VecDeque::new()),
            owed: Mutex::new(HashSet::new()),
        });
        // writer
        let shw = sh.clone();
        std::thread::Builder::new()
            .name("ext-rpc-writer".into())
            .spawn(move || {
                while let Ok(m) = rx.recv() {
                    match m {
                        Out::Line(l) => {
                            let n = l.len();
                            let failed = writer
                                .write_all(l.as_bytes())
                                .and_then(|_| writer.flush())
                                .is_err();
                            shw.queued.fetch_sub(n, Ordering::SeqCst);
                            *shw.last_write.lock().unwrap() = std::time::Instant::now();
                            if failed {
                                shw.mark_dead(
                                    "could not write to the extension (its stdin is closed)".into(),
                                );
                                break;
                            }
                        }
                        Out::Close => break,
                    }
                }
                // dropping the writer closes the extension's stdin
            })
            .expect("spawn writer");
        // reader
        let shr = sh.clone();
        std::thread::Builder::new()
            .name("ext-rpc-reader".into())
            .spawn(move || reader_loop(reader, shr, handler))
            .expect("spawn reader");
        Rpc { sh }
    }

    /// How long the extension may read nothing before a long queue ends the connection
    /// (default [`QUEUE_STALL`]; tests shorten it).
    pub fn set_stall(&self, d: std::time::Duration) {
        self.sh
            .stall_ms
            .store(d.as_millis() as u64, Ordering::SeqCst);
    }

    pub fn dead_reason(&self) -> Option<String> {
        self.sh.dead.lock().unwrap().clone()
    }
    pub fn is_dead(&self) -> bool {
        self.dead_reason().is_some()
    }
    /// Count of lines that were not valid JSON-RPC (fuzz tests and diagnostics).
    pub fn bad_line_count(&self) -> usize {
        self.sh.bad_lines.load(Ordering::Relaxed)
    }
    /// Close the connection from our side. The death callback still runs.
    pub fn close(&self, reason: &str) {
        self.sh.mark_dead(reason.to_string());
    }

    /// Close on purpose (we are stopping the process ourselves): the death callback does not run.
    pub fn close_silently(&self, reason: &str) {
        self.sh.on_dead.lock().unwrap().take();
        self.sh.mark_dead(reason.to_string());
    }

    pub fn notify(&self, method: &str, params: Value) {
        if self.is_dead() {
            return;
        }
        self.sh
            .send_value(&json!({"jsonrpc":"2.0","method":method,"params":params}));
    }

    pub fn call(&self, method: &str, params: Value, timeout: Duration) -> Result<Value, RpcError> {
        self.call_cancellable(method, params, timeout, None)
    }

    /// Like [`Rpc::call`]; setting `cancel` ends the wait early with [`RpcError::Cancelled`].
    pub fn call_cancellable(
        &self,
        method: &str,
        params: Value,
        timeout: Duration,
        cancel: Option<&AtomicBool>,
    ) -> Result<Value, RpcError> {
        self.call_with_id(method, params, timeout, cancel, &mut 0)
    }

    /// Like [`Rpc::call_cancellable`]; `id_out` gets the request id (0 when nothing was sent),
    /// so the caller can ask [`Rpc::is_owed`] after a timeout or a cancel.
    pub fn call_with_id(
        &self,
        method: &str,
        params: Value,
        timeout: Duration,
        cancel: Option<&AtomicBool>,
        id_out: &mut i64,
    ) -> Result<Value, RpcError> {
        if let Some(r) = self.dead_reason() {
            return Err(RpcError::Closed(r));
        }
        let id = self.sh.next_id.fetch_add(1, Ordering::Relaxed);
        *id_out = id;
        let (s, r) = channel();
        {
            let mut p = self.sh.pending.lock().unwrap();
            // re-check under the lock so a death between the two checks cannot strand us
            if let Some(reason) = self.dead_reason() {
                return Err(RpcError::Closed(reason));
            }
            p.insert(id, s);
        }
        self.sh
            .send_value(&json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}));
        let deadline = Instant::now() + timeout;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let slice = left.min(Duration::from_millis(25));
            match r.recv_timeout(slice) {
                Ok(res) => return res,
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(RpcError::Closed(
                        self.dead_reason().unwrap_or_else(|| "closed".into()),
                    ));
                }
                Err(RecvTimeoutError::Timeout) => {
                    if cancel.is_some_and(|c| c.load(Ordering::Relaxed)) {
                        self.abandon(id);
                        return Err(RpcError::Cancelled);
                    }
                    if left.is_zero() || Instant::now() >= deadline {
                        self.abandon(id);
                        return Err(RpcError::Timeout);
                    }
                }
            }
        }
    }

    /// Answer every request that is waiting with the error `code` now (the extension is being
    /// stopped: nobody should wait for answers that will not come). A late answer is dropped.
    pub fn fail_pending(&self, code: i64, message: &str) {
        let pend: Vec<_> = self.sh.pending.lock().unwrap().drain().collect();
        for (_, s) in pend {
            let _ = s.send(Err(RpcError::Remote {
                code,
                message: message.to_string(),
                data: None,
            }));
        }
    }

    /// True while a request that timed out or was cancelled has had no answer from a live
    /// extension (it may still be working on it).
    pub fn is_owed(&self, id: i64) -> bool {
        !self.is_dead() && self.sh.owed.lock().unwrap().contains(&id)
    }

    fn abandon(&self, id: i64) {
        self.sh.owed.lock().unwrap().insert(id);
        {
            let mut c = self.sh.cancelled.lock().unwrap();
            c.push_back(id);
            if c.len() > KEEP_CANCELLED {
                c.pop_front();
            }
        }
        // (inserted before the pending entry is taken, so an answer in between is not lost)
        if self.sh.pending.lock().unwrap().remove(&id).is_none() {
            self.sh.owed.lock().unwrap().remove(&id);
        }
        self.notify("$/cancel", json!({"id": id}));
    }
}

fn reader_loop<R: Read>(reader: R, sh: Arc<Shared>, handler: Arc<dyn Incoming>) {
    let mut r = BufReader::with_capacity(64 * 1024, reader);
    let mut buf = Vec::new();
    let mut bad: VecDeque<Instant> = VecDeque::new();
    let mut window_start = Instant::now();
    let mut window_bytes: u64 = 0;
    loop {
        match read_line_capped(&mut r, &mut buf, MAX_LINE) {
            Err(e) => {
                sh.mark_dead(format!("read failed: {e}"));
                return;
            }
            Ok(Err(n)) => {
                sh.mark_dead(format!(
                    "protocol error: a line of {n} bytes is over the 4 MiB limit"
                ));
                return;
            }
            Ok(Ok(None)) => {
                sh.mark_dead("the extension closed its output (it exited)".into());
                return;
            }
            Ok(Ok(Some(n))) => {
                let now = Instant::now();
                if now.duration_since(window_start) > Duration::from_secs(60) {
                    window_start = now;
                    window_bytes = 0;
                }
                window_bytes += n as u64 + 1;
                if window_bytes > FLOOD_BYTES_PER_MIN {
                    sh.mark_dead("stdout flooding: more than 64 MiB in a minute".into());
                    return;
                }
                if n == 0 {
                    continue;
                }
                sh.lines_in.fetch_add(1, Ordering::Relaxed);
                let parsed: Option<Value> = serde_json::from_slice(&buf).ok().filter(is_message);
                let Some(msg) = parsed else {
                    sh.bad_lines.fetch_add(1, Ordering::Relaxed);
                    bad.push_back(now);
                    while bad
                        .front()
                        .is_some_and(|t| now.duration_since(*t) > Duration::from_secs(60))
                    {
                        bad.pop_front();
                    }
                    tracing::debug!(len = n, "ignored a line that is not JSON-RPC");
                    if bad.len() > BAD_LINES_PER_MIN {
                        sh.mark_dead("more than 20 lines a minute that are not JSON-RPC".into());
                        return;
                    }
                    continue;
                };
                dispatch(&sh, &handler, msg);
            }
        }
    }
}

/// A JSON-RPC 2.0 object we can act on.
fn is_message(v: &Value) -> bool {
    let Some(o) = v.as_object() else { return false };
    if o.get("jsonrpc").and_then(|j| j.as_str()) != Some("2.0") {
        return false;
    }
    if let Some(m) = o.get("method") {
        return m.is_string();
    }
    o.contains_key("id") && (o.contains_key("result") || o.contains_key("error"))
}

fn dispatch(sh: &Arc<Shared>, handler: &Arc<dyn Incoming>, msg: Value) {
    let method = msg.get("method").and_then(|m| m.as_str()).map(String::from);
    let id = msg.get("id").cloned();
    match (method, id) {
        (Some(method), Some(id)) if !id.is_null() => {
            // a request from the extension
            if sh.incoming_active.fetch_add(1, Ordering::SeqCst) >= MAX_INCOMING {
                sh.incoming_active.fetch_sub(1, Ordering::SeqCst);
                sh.send_value(&json!({"jsonrpc":"2.0","id":id,"error":{"code":-32603,"message":"too many requests in flight"}}));
                return;
            }
            let params = msg.get("params").cloned().unwrap_or(Value::Null);
            let sh2 = sh.clone();
            let h = handler.clone();
            std::thread::Builder::new()
                .name("ext-rpc-incoming".into())
                .spawn(move || {
                    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| h.request_cx(&method, params, &CancelView { sh: sh2.clone() })));
                    let reply = match res {
                        Ok(Ok(v)) => json!({"jsonrpc":"2.0","id":id,"result":v}),
                        Ok(Err((code, message, data))) => {
                            let mut e = json!({"code":code,"message":message});
                            if let Some(d) = data {
                                e["data"] = d;
                            }
                            json!({"jsonrpc":"2.0","id":id,"error":e})
                        }
                        Err(_) => json!({"jsonrpc":"2.0","id":id,"error":{"code":-32603,"message":"internal error"}}),
                    };
                    sh2.send_value(&reply);
                    sh2.incoming_active.fetch_sub(1, Ordering::SeqCst);
                })
                .ok();
        }
        (Some(method), _) => {
            let params = msg.get("params").cloned().unwrap_or(Value::Null);
            let h = handler.clone();
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                h.notification(&method, params)
            }));
        }
        (None, Some(id)) => {
            let Some(id) = id.as_i64() else { return };
            let waiter = sh.pending.lock().unwrap().remove(&id);
            let Some(w) = waiter else {
                // an answer to a request we gave up on: the extension is done with it
                sh.owed.lock().unwrap().remove(&id);
                return; // unknown or cancelled id: dropped
            };
            let res = if let Some(e) = msg.get("error") {
                Err(RpcError::Remote {
                    code: e.get("code").and_then(|c| c.as_i64()).unwrap_or(-32603),
                    message: e
                        .get("message")
                        .and_then(|c| c.as_str())
                        .unwrap_or("")
                        .to_string(),
                    data: e.get("data").cloned(),
                })
            } else {
                Ok(msg.get("result").cloned().unwrap_or(Value::Null))
            };
            let _ = w.send(res);
        }
        _ => {}
    }
}
