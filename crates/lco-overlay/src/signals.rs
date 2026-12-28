//! SIGUSR1 (show), SIGUSR2 (a notice to show without the menu) and SIGTERM (leave) as bytes on a
//! pipe the loop can poll next to Wayland.

use std::sync::atomic::{AtomicI32, Ordering};

static WRITE_FD: AtomicI32 = AtomicI32::new(-1);

/// What arrived.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sig {
    /// SIGUSR1: show the menu.
    Show,
    /// SIGUSR2: show what the console wrote for over the app in front, and nothing more: a notice
    /// (`lco_core::guide::notice_path`) and the web browser's tab strip (`strip_path`).
    Notice,
    /// SIGTERM (or SIGINT): leave.
    Term,
}

extern "C" fn handler(sig: libc::c_int) {
    let b: u8 = match sig {
        libc::SIGUSR1 => b'u',
        libc::SIGUSR2 => b'n',
        _ => b't',
    };
    let fd = WRITE_FD.load(Ordering::Relaxed);
    if fd >= 0 {
        // SAFETY: write is async-signal-safe; a full pipe just drops the byte
        unsafe { libc::write(fd, (&b as *const u8).cast(), 1) };
    }
}

pub struct Signals {
    read: i32,
}

impl Signals {
    /// Install the handlers. The fds live as long as the process.
    pub fn install() -> Option<Signals> {
        let mut fds = [0i32; 2];
        // SAFETY: fds is an array of two ints
        if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_NONBLOCK | libc::O_CLOEXEC) } != 0 {
            return None;
        }
        WRITE_FD.store(fds[1], Ordering::Relaxed);
        for s in [libc::SIGUSR1, libc::SIGUSR2, libc::SIGTERM, libc::SIGINT] {
            // SAFETY: a plain handler that only writes to a pipe
            unsafe {
                let mut sa: libc::sigaction = std::mem::zeroed();
                sa.sa_sigaction = handler as *const () as usize;
                sa.sa_flags = libc::SA_RESTART;
                libc::sigemptyset(&mut sa.sa_mask);
                libc::sigaction(s, &sa, std::ptr::null_mut());
            }
        }
        // the console starts us with SIGUSR1 and SIGUSR2 blocked, so a tap that came early waited:
        // now it may come
        // SAFETY: a plain signal-mask change of this thread
        unsafe {
            let mut set: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut set);
            libc::sigaddset(&mut set, libc::SIGUSR1);
            libc::sigaddset(&mut set, libc::SIGUSR2);
            libc::sigprocmask(libc::SIG_UNBLOCK, &set, std::ptr::null_mut());
        }
        Some(Signals { read: fds[0] })
    }

    pub fn fd(&self) -> i32 {
        self.read
    }

    /// The signals that came since the last call, in order.
    pub fn drain(&self) -> Vec<Sig> {
        let mut out = Vec::new();
        let mut buf = [0u8; 64];
        loop {
            // SAFETY: reading into our own buffer
            let n = unsafe { libc::read(self.read, buf.as_mut_ptr().cast(), buf.len()) };
            if n <= 0 {
                break;
            }
            out.extend(buf[..n as usize].iter().map(|b| match b {
                b'u' => Sig::Show,
                b'n' => Sig::Notice,
                _ => Sig::Term,
            }));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signals_arrive_in_order_on_the_pipe() {
        let s = Signals::install().expect("pipe");
        assert!(s.drain().is_empty());
        // SAFETY: raising our own signals, which now have handlers
        unsafe {
            libc::raise(libc::SIGUSR1);
            libc::raise(libc::SIGUSR2);
            libc::raise(libc::SIGTERM);
        }
        assert_eq!(s.drain(), vec![Sig::Show, Sig::Notice, Sig::Term]);
        assert!(s.drain().is_empty());
    }
}
