//! The threads of an app. Nobody lets go of one: glibc still reads from a thread that it has detached, and one that ends in
//! that moment takes the whole process with it (sourceware bug 19951). So each is kept, and joined once it has ended.

use std::io;
use std::sync::{Mutex, PoisonError};
use std::thread::{Builder, JoinHandle};

/// Those that nobody has joined yet. It is never dropped: what still runs at the end ends with the process.
static KEPT: Mutex<Vec<JoinHandle<()>>> = Mutex::new(Vec::new());

/// Begins a thread, after it has joined those that have ended.
pub fn begin(builder: Builder, what: impl FnOnce() + Send + 'static) -> io::Result<()> {
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    for ended in kept.extract_if(.., |t| t.is_finished()) {
        // One that panicked has said why.
        let _ = ended.join();
    }
    kept.push(builder.spawn(what)?);
    Ok(())
}
