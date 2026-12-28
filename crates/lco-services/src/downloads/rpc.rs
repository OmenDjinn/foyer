//! aria2's JSON-RPC over plain HTTP on the loopback, with no crate: one POST per call on a fresh connection
//! (the engine answers in a few milliseconds; a call a second costs nothing worth a pool). The secret goes first in
//! `params` as aria2 wants it (`"token:<secret>"`; an empty secret is `"token:"`, which an aria2 without a secret
//! takes). SPDX-License-Identifier: GPL-3.0-only

use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::Duration;

/// What went wrong with one call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RpcError {
    /// nothing listens, or it could not be reached in time
    Connect(String),
    Io(String),
    /// an HTTP answer with no JSON-RPC body
    Http(u16),
    Json(String),
    /// aria2 answered with an error (its code and message)
    Aria2 {
        code: i64,
        message: String,
    },
}

impl std::fmt::Display for RpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RpcError::Connect(e) => write!(f, "could not connect: {e}"),
            RpcError::Io(e) => write!(f, "{e}"),
            RpcError::Http(c) => write!(f, "HTTP {c}"),
            RpcError::Json(e) => write!(f, "bad answer: {e}"),
            RpcError::Aria2 { code, message } => write!(f, "aria2 error {code}: {message}"),
        }
    }
}

impl RpcError {
    /// aria2 said the download is not known (removed, or never there).
    pub fn is_not_found(&self) -> bool {
        matches!(self, RpcError::Aria2 { message, .. } if message.contains("not found") || message.contains("No such"))
    }
}

/// One aria2 to talk to.
#[derive(Clone, Debug)]
pub struct Rpc {
    addr: SocketAddr,
    secret: String,
    timeout: Duration,
}

/// At most this much of an answer is read (a `tellActive` of hundreds of downloads is far below it).
const MAX_BODY: usize = 16 << 20;

impl Rpc {
    /// The aria2 on `127.0.0.1:<port>`, no secret, three seconds for a call.
    pub fn new(port: u16) -> Rpc {
        Rpc {
            addr: SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
            secret: String::new(),
            timeout: Duration::from_secs(3),
        }
    }
    pub fn with_timeout(mut self, d: Duration) -> Rpc {
        self.timeout = d;
        self
    }
    pub fn with_secret(mut self, s: &str) -> Rpc {
        self.secret = s.into();
        self
    }
    pub fn port(&self) -> u16 {
        self.addr.port()
    }

    /// One call; `params` without the token.
    pub fn call(&self, method: &str, params: Vec<Value>) -> Result<Value, RpcError> {
        let mut all = vec![Value::String(format!("token:{}", self.secret))];
        all.extend(params);
        let body =
            json!({"jsonrpc": "2.0", "id": "lco", "method": method, "params": all}).to_string();
        let mut s = TcpStream::connect_timeout(&self.addr, self.timeout)
            .map_err(|e| RpcError::Connect(e.to_string()))?;
        let _ = s.set_read_timeout(Some(self.timeout));
        let _ = s.set_write_timeout(Some(self.timeout));
        let head = format!(
            "POST /jsonrpc HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        s.write_all(head.as_bytes())
            .and_then(|_| s.write_all(body.as_bytes()))
            .map_err(|e| RpcError::Io(e.to_string()))?;
        let (code, text) = read_response(&mut s)?;
        parse_response(code, &text)
    }
}

/// The status code and the body of an HTTP/1.1 answer on `r`: the headers to the blank line, then `Content-Length`
/// bytes, or everything to the end when there is none.
fn read_response(r: &mut impl Read) -> Result<(u16, String), RpcError> {
    let mut buf = Vec::with_capacity(4096);
    let mut chunk = [0u8; 4096];
    let header_end = loop {
        if let Some(p) = find(&buf, b"\r\n\r\n") {
            break p;
        }
        if buf.len() > 64 << 10 {
            return Err(RpcError::Io("the headers do not end".into()));
        }
        let n = r
            .read(&mut chunk)
            .map_err(|e| RpcError::Io(e.to_string()))?;
        if n == 0 {
            return Err(RpcError::Io("the answer ended in its headers".into()));
        }
        buf.extend_from_slice(&chunk[..n]);
    };
    let headers = String::from_utf8_lossy(&buf[..header_end]).into_owned();
    let mut lines = headers.lines();
    let status = lines.next().unwrap_or("");
    let code: u16 = status
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .ok_or_else(|| RpcError::Io(format!("no status line: {status:?}")))?;
    let length: Option<usize> = lines
        .filter_map(|l| l.split_once(':'))
        .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, v)| v.trim().parse().ok());
    let mut body = buf[header_end + 4..].to_vec();
    match length {
        Some(len) => {
            if len > MAX_BODY {
                return Err(RpcError::Io("the answer is too big".into()));
            }
            while body.len() < len {
                let n = r
                    .read(&mut chunk)
                    .map_err(|e| RpcError::Io(e.to_string()))?;
                if n == 0 {
                    break;
                }
                body.extend_from_slice(&chunk[..n]);
            }
            body.truncate(len);
        }
        None => loop {
            let n = r
                .read(&mut chunk)
                .map_err(|e| RpcError::Io(e.to_string()))?;
            if n == 0 {
                break;
            }
            body.extend_from_slice(&chunk[..n]);
            if body.len() > MAX_BODY {
                return Err(RpcError::Io("the answer is too big".into()));
            }
        },
    }
    Ok((code, String::from_utf8_lossy(&body).into_owned()))
}

/// The `result` of a JSON-RPC answer, or its error. aria2 answers an error with HTTP 4xx and a JSON body that
/// says what; a non-JSON body is an HTTP error.
fn parse_response(code: u16, text: &str) -> Result<Value, RpcError> {
    let v: Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(e) => {
            return Err(if code == 200 {
                RpcError::Json(e.to_string())
            } else {
                RpcError::Http(code)
            });
        }
    };
    if let Some(err) = v.get("error") {
        return Err(RpcError::Aria2 {
            code: err.get("code").and_then(Value::as_i64).unwrap_or(0),
            // it is shown and logged: never with the key of a signed address
            message: lco_core::downloads::without_keys(
                err.get("message").and_then(Value::as_str).unwrap_or(""),
            ),
        });
    }
    if code != 200 {
        return Err(RpcError::Http(code));
    }
    Ok(v.get("result").cloned().unwrap_or(Value::Null))
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    /// A server that answers one request with `body` and gives back what it read.
    fn one_shot(
        status: &'static str,
        body: &'static str,
    ) -> (u16, std::thread::JoinHandle<String>) {
        let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = l.local_addr().unwrap().port();
        let j = std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let mut got = Vec::new();
            let mut b = [0u8; 1024];
            loop {
                let n = s.read(&mut b).unwrap();
                got.extend_from_slice(&b[..n]);
                if let Some(p) = find(&got, b"\r\n\r\n") {
                    let h = String::from_utf8_lossy(&got[..p]).to_string();
                    let len: usize = h
                        .lines()
                        .filter_map(|l| l.split_once(':'))
                        .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
                        .map(|(_, v)| v.trim().parse().unwrap())
                        .unwrap();
                    if got.len() >= p + 4 + len {
                        break;
                    }
                }
            }
            let resp = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            );
            s.write_all(resp.as_bytes()).unwrap();
            String::from_utf8_lossy(&got).into_owned()
        });
        (port, j)
    }

    #[test]
    fn a_call_carries_the_token_first_and_reads_the_result() {
        let (port, j) = one_shot(
            "200 OK",
            r#"{"id":"lco","jsonrpc":"2.0","result":{"version":"1.37.0"}}"#,
        );
        let r = Rpc::new(port).call("aria2.getVersion", vec![]).unwrap();
        assert_eq!(r["version"], "1.37.0");
        let req = j.join().unwrap();
        assert!(req.starts_with("POST /jsonrpc HTTP/1.1\r\n"), "{req}");
        let body = req.split("\r\n\r\n").nth(1).unwrap();
        let v: Value = serde_json::from_str(body).unwrap();
        assert_eq!(v["method"], "aria2.getVersion");
        assert_eq!(v["params"][0], "token:");
    }

    #[test]
    fn an_aria2_error_is_its_code_and_words() {
        let (port, _j) = one_shot(
            "404 Not Found",
            r#"{"id":"lco","jsonrpc":"2.0","error":{"code":1,"message":"GID abc is not found"}}"#,
        );
        let e = Rpc::new(port)
            .call("aria2.tellStatus", vec![json!("abc")])
            .unwrap_err();
        assert_eq!(
            e,
            RpcError::Aria2 {
                code: 1,
                message: "GID abc is not found".into()
            }
        );
        assert!(e.is_not_found());
    }

    #[test]
    fn nothing_listening_is_a_connect_error() {
        // port 1 is never handed out by the system, so nothing takes it in between (a port just given back can be
        // another process's a moment later)
        let e = Rpc::new(1)
            .with_timeout(Duration::from_millis(500))
            .call("aria2.getVersion", vec![])
            .unwrap_err();
        assert!(matches!(e, RpcError::Connect(_)), "{e:?}");
    }

    #[test]
    fn answers_are_parsed_by_their_shape() {
        assert_eq!(parse_response(200, r#"{"result": 3}"#).unwrap(), json!(3));
        assert_eq!(parse_response(500, "<html>"), Err(RpcError::Http(500)));
        assert!(matches!(
            parse_response(200, "<html>"),
            Err(RpcError::Json(_))
        ));
        assert_eq!(
            parse_response(200, r#"{"result": 1}"#).unwrap(),
            json!(1),
            "a 200 without a body error is a result"
        );
        let mut r: &[u8] = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}";
        assert_eq!(read_response(&mut r).unwrap(), (200, "{}".into()));
        let mut r: &[u8] = b"HTTP/1.1 200 OK\r\n\r\n{\"a\":1}";
        assert_eq!(read_response(&mut r).unwrap(), (200, "{\"a\":1}".into()));
        let mut r: &[u8] = b"garbage";
        assert!(read_response(&mut r).is_err());
    }
}
