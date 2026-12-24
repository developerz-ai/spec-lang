//! SIGINT and SIGTERM as something to wait for: they end an app that stays, between two turns.

use super::threads;
use std::ffi::c_void;
use std::io::{self, Read};
use std::os::fd::IntoRawFd;
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::thread::Builder;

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

pub fn is_told() -> bool {
    CAME.load(Ordering::SeqCst)
}

/// Hears both signals from here on. `told` is called at the first, on a thread of its own.
pub fn hear(told: impl FnOnce() + Send + 'static) -> io::Result<()> {
    let (mut pipe, other) = UnixStream::pair()?;
    other.set_nonblocking(true)?;
    PIPE.store(other.into_raw_fd(), Ordering::SeqCst);
    for number in [SIGINT, SIGTERM] {
        // SAFETY: `came` does only what a handler may, and what it reads was set above.
        unsafe { signal(number, came) };
    }
    threads::begin(Builder::new(), move || {
        if pipe.read_exact(&mut [0]).is_ok() {
            told();
        }
    })
}
