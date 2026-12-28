#![allow(dead_code)]
//! A tiny local HTTP server for the broker tests. Nothing here leaves the machine.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct Req {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Req {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

pub struct Resp {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub delay: Duration,
}

impl Resp {
    pub fn ok(body: &str) -> Resp {
        Resp {
            status: 200,
            headers: vec![],
            body: body.as_bytes().to_vec(),
            delay: Duration::ZERO,
        }
    }
    pub fn status(code: u16, body: &str) -> Resp {
        Resp {
            status: code,
            headers: vec![],
            body: body.as_bytes().to_vec(),
            delay: Duration::ZERO,
        }
    }
    pub fn redirect(to: &str) -> Resp {
        Resp {
            status: 302,
            headers: vec![("Location".into(), to.into())],
            body: vec![],
            delay: Duration::ZERO,
        }
    }
}

type Handler = Box<dyn Fn(&Req) -> Resp + Send + Sync>;

pub struct Mock {
    pub addr: SocketAddr,
    pub hits: Arc<Mutex<Vec<Req>>>,
    pub down: Arc<AtomicBool>,
    pub max_concurrent: Arc<AtomicUsize>,
    handler: Arc<Mutex<Handler>>,
    stop: Arc<AtomicBool>,
}

impl Mock {
    pub fn start(h: impl Fn(&Req) -> Resp + Send + Sync + 'static) -> Mock {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        l.set_nonblocking(true).unwrap();
        let addr = l.local_addr().unwrap();
        let hits = Arc::new(Mutex::new(vec![]));
        let down = Arc::new(AtomicBool::new(false));
        let stop = Arc::new(AtomicBool::new(false));
        let active = Arc::new(AtomicUsize::new(0));
        let max = Arc::new(AtomicUsize::new(0));
        let handler: Arc<Mutex<Handler>> = Arc::new(Mutex::new(Box::new(h)));
        let (hits2, down2, stop2, handler2, active2, max2) = (
            hits.clone(),
            down.clone(),
            stop.clone(),
            handler.clone(),
            active.clone(),
            max.clone(),
        );
        std::thread::spawn(move || {
            while !stop2.load(Ordering::SeqCst) {
                match l.accept() {
                    Ok((s, _)) => {
                        if down2.load(Ordering::SeqCst) {
                            drop(s);
                            continue;
                        }
                        let (hits, handler, active, max) = (
                            hits2.clone(),
                            handler2.clone(),
                            active2.clone(),
                            max2.clone(),
                        );
                        std::thread::spawn(move || serve(s, hits, handler, active, max));
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(5)),
                }
            }
        });
        Mock {
            addr,
            hits,
            down,
            max_concurrent: max,
            handler,
            stop,
        }
    }
    pub fn set(&self, h: impl Fn(&Req) -> Resp + Send + Sync + 'static) {
        *self.handler.lock().unwrap() = Box::new(h);
    }
    pub fn count(&self) -> usize {
        self.hits.lock().unwrap().len()
    }
    pub fn last(&self) -> Req {
        self.hits
            .lock()
            .unwrap()
            .last()
            .cloned()
            .expect("a request")
    }
}

impl Drop for Mock {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

fn serve(
    mut s: TcpStream,
    hits: Arc<Mutex<Vec<Req>>>,
    handler: Arc<Mutex<Handler>>,
    active: Arc<AtomicUsize>,
    max: Arc<AtomicUsize>,
) {
    let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let head_end = loop {
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i;
        }
        match s.read(&mut chunk) {
            Ok(0) | Err(_) => return,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
        }
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
    let mut lines = head.lines();
    let first = lines.next().unwrap_or("");
    let mut parts = first.split(' ');
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("").to_string();
    let headers: Vec<(String, String)> = lines
        .filter_map(|l| {
            l.split_once(':')
                .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        })
        .collect();
    let clen: usize = headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, v)| v.parse().ok())
        .unwrap_or(0);
    let mut body = buf[head_end + 4..].to_vec();
    while body.len() < clen {
        match s.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => body.extend_from_slice(&chunk[..n]),
        }
    }
    let req = Req {
        method,
        path,
        headers,
        body,
    };
    hits.lock().unwrap().push(req.clone());
    let n = active.fetch_add(1, Ordering::SeqCst) + 1;
    max.fetch_max(n, Ordering::SeqCst);
    let resp = (handler.lock().unwrap())(&req);
    if !resp.delay.is_zero() {
        std::thread::sleep(resp.delay);
    }
    active.fetch_sub(1, Ordering::SeqCst);
    let mut out = format!(
        "HTTP/1.1 {} X\r\nContent-Length: {}\r\nConnection: close\r\n",
        resp.status,
        resp.body.len()
    );
    for (k, v) in &resp.headers {
        out.push_str(&format!("{k}: {v}\r\n"));
    }
    out.push_str("\r\n");
    let _ = s.write_all(out.as_bytes());
    let _ = s.write_all(&resp.body);
    let _ = s.flush();
}
