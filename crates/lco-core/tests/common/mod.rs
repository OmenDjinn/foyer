//! Helpers the integration tests share; each test binary uses only some of them.
//! SPDX-License-Identifier: GPL-3.0-only
#![allow(dead_code)]

use std::time::{Duration, Instant};

/// Is the process there and not a zombie?
pub fn alive(pid: u32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat"))
        .ok()
        .and_then(|t| {
            t.rsplit_once(')')
                .map(|(_, r)| r.trim_start().chars().next())
        })
        .flatten()
        .is_some_and(|s| s != 'Z' && s != 'X')
}

/// Poll `cond` for up to ten seconds, then fail the test naming `what`.
pub fn wait_until(what: &str, mut cond: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !cond() {
        assert!(Instant::now() < end, "timed out waiting for: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}
