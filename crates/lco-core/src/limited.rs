//! Programs that are waited for only so long. SPDX-License-Identifier: GPL-3.0-only

use std::io::Read;
use std::process::{Command, Output, Stdio};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How often it is looked whether a program has ended.
const LOOK: Duration = Duration::from_millis(2);

/// Runs `cmd` to its end and gives what it printed. One that takes longer than `limit` is ended: an error, as when it
/// could not be started.
pub fn output(cmd: &mut Command, limit: Duration) -> Result<Output, String> {
    let name = cmd.get_program().to_string_lossy().into_owned();
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{name}: {e}"))?;
    // read while it runs: one that prints more than a pipe holds would wait for that for ever
    let (out, err) = (read(child.stdout.take()), read(child.stderr.take()));
    let end = Instant::now() + limit;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < end => std::thread::sleep(LOOK),
            other => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(match other {
                    Err(e) => format!("{name}: {e}"),
                    _ => format!("{name}: no answer"),
                });
            }
        }
    };
    let all = |r: JoinHandle<Vec<u8>>| r.join().unwrap_or_default();
    Ok(Output {
        status,
        stdout: all(out),
        stderr: all(err),
    })
}

fn read(from: Option<impl Read + Send + 'static>) -> JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut all = vec![];
        if let Some(mut f) = from {
            let _ = f.read_to_end(&mut all);
        }
        all
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(what: &str, ms: u64) -> Result<Output, String> {
        output(
            Command::new("sh").args(["-c", what]),
            Duration::from_millis(ms),
        )
    }

    #[test]
    fn what_a_program_printed_and_how_it_ended() {
        let o = sh("echo out; echo err >&2; exit 3", 5000).unwrap();
        assert_eq!((o.stdout, o.stderr), (b"out\n".into(), b"err\n".into()));
        assert_eq!(o.status.code(), Some(3));
        assert!(output(&mut Command::new("/no/such/program"), LOOK).is_err());
    }

    #[test]
    fn more_than_a_pipe_holds_is_read_too() {
        let o = sh("head -c 300000 /dev/zero", 5000).unwrap();
        assert_eq!(o.stdout.len(), 300_000);
    }

    #[test]
    fn one_that_does_not_answer_is_ended() {
        let t = Instant::now();
        assert_eq!(sh("exec sleep 20", 150).unwrap_err(), "sh: no answer");
        assert!(t.elapsed() < Duration::from_secs(5));
    }
}
