//! SIGINT and SIGTERM as something to wait for: they end an app that stays, between two turns.

use std::ffi::c_void;
use std::io::{self, ErrorKind, Read};
use std::os::fd::IntoRawFd;
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::time::Duration;

const SIGINT: i32 = 2;
const SIGTERM: i32 = 15;

/// Whether one came, and the end of a pipe that then has something to read.
static CAME: AtomicBool = AtomicBool::new(false);
static PIPE: AtomicI32 = AtomicI32::new(-1);

unsafe extern "C" {
    fn signal(number: i32, handler: extern "C" fn(i32)) -> usize;
    fn write(fd: i32, bytes: *const c_void, count: usize) -> isize;
}

extern "C" fn came(_: i32) {
    CAME.store(true, Ordering::SeqCst);
    // SAFETY: `write` may be called in a handler, with one byte that lives for ever. When it cannot take one, there is
    // one to read already.
    unsafe { write(PIPE.load(Ordering::SeqCst), b"!".as_ptr().cast(), 1) };
}

/// Both signals from here on.
#[derive(Debug)]
pub struct Signals {
    pipe: UnixStream,
}

impl Signals {
    pub fn heard() -> io::Result<Self> {
        let (pipe, other) = UnixStream::pair()?;
        other.set_nonblocking(true)?;
        PIPE.store(other.into_raw_fd(), Ordering::SeqCst);
        for number in [SIGINT, SIGTERM] {
            // SAFETY: `came` does only what a handler may, and what it reads was set above.
            unsafe { signal(number, came) };
        }
        Ok(Signals { pipe })
    }

    pub fn came(&self) -> bool {
        CAME.load(Ordering::SeqCst)
    }

    /// Sleeps so long, or until one comes.
    pub fn sleep(&mut self, time: Duration) -> io::Result<()> {
        if time.is_zero() || self.came() {
            return Ok(());
        }
        self.pipe.set_read_timeout(Some(time))?;
        match self.pipe.read(&mut [0]) {
            Ok(_) => Ok(()),
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted) => {
                Ok(())
            }
            Err(e) => Err(e),
        }
    }
}
