//! One `flock(2)` around a rule: shared for a rule that only reads the state, exclusive for one that writes it.

use std::fs::{File, OpenOptions, TryLockError};
use std::hash::{BuildHasher, RandomState};
use std::io;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

/// Shared for rules that only read the state, exclusive for rules that write it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Shared,
    Exclusive,
}

/// How long a command waits for the others that use the store.
pub const PATIENCE: Duration = Duration::from_secs(30);

/// The pause before the second try. Each after it is twice as long, up to `LONGEST`.
const FIRST: Duration = Duration::from_millis(1);
const LONGEST: Duration = Duration::from_millis(50);

#[derive(Debug)]
pub enum LockError {
    /// Others held it for the whole of the patience.
    Contended,
    /// The lock file cannot be created, opened or locked.
    Unavailable(io::Error),
}

/// A held `flock(2)`. Dropping it closes the file, which releases the lock.
#[derive(Debug)]
pub struct Lock {
    _file: File,
}

/// Creates the lock file if missing (it is never deleted) and takes the lock without ever blocking in the kernel.
pub fn acquire(path: &Path, mode: Mode, patience: Duration) -> Result<Lock, LockError> {
    // Its owner's alone, as the store is: whoever can open it can hold it.
    let mut own = OpenOptions::new();
    own.write(true).create(true).truncate(false).mode(0o600);
    let file = own.open(path).map_err(LockError::Unavailable)?;
    let deadline = Instant::now() + patience;
    let mut pause = FIRST;
    loop {
        let attempt = match mode {
            Mode::Shared => file.try_lock_shared(),
            Mode::Exclusive => file.try_lock(),
        };
        match attempt {
            Ok(()) => return Ok(Lock { _file: file }),
            Err(TryLockError::Error(why)) => return Err(LockError::Unavailable(why)),
            Err(TryLockError::WouldBlock) => {
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return Err(LockError::Contended);
                }
                thread::sleep(some_of(pause).min(left));
                pause = LONGEST.min(pause * 2);
            }
        }
    }
}

/// Between half of the pause and all of it, so that those who wait do not all try at once.
fn some_of(pause: Duration) -> Duration {
    let drawn = RandomState::new().hash_one(()) % 1000;
    pause / 2 + pause * drawn as u32 / 2000
}
