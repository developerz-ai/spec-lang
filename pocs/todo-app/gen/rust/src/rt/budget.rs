//! A program that does not end stops. Two counts, kept per thread: nested calls of functions that can reach themselves,
//! which would run the stack out, and `while` turns with those same calls, which would run for ever. The printer
//! counts only there: everything else a program does is finite in its data.

use super::{R, stop};
use std::cell::Cell;

/// Turns and calls one check's machine may take. The engine allows as many evaluation steps, and a turn is at least
/// one of those, so nothing it finishes stops here.
const TURNS: u64 = 20_000_000;
/// Nested calls: the engine's limit on nested evaluations.
const DEPTH: u32 = 30_000;
/// Room for [`DEPTH`] calls of any size a printed function has; address space, used only when touched.
const STACK: usize = 512 << 20;

thread_local! {
    static TURNS_LEFT: Cell<u64> = const { Cell::new(u64::MAX) };
    /// On a thread that is not [`with_stack`]'s, a tenth: what an ordinary stack holds.
    static CALLS_LEFT: Cell<u32> = const { Cell::new(DEPTH / 10) };
}

/// Runs `f` where nested calls have room. Without address space for that stack, runs it here with fewer of them.
pub fn with_stack<T: Send>(f: impl Fn() -> T + Sync) -> T {
    let deep = || {
        CALLS_LEFT.set(DEPTH);
        f()
    };
    std::thread::scope(|s| match std::thread::Builder::new().stack_size(STACK).spawn_scoped(s, deep) {
        Ok(thread) => thread.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
        Err(_) => f(),
    })
}

/// A check begins: its machine gets every turn. An app never calls it, and its turns are not counted down to an end.
pub fn refill() {
    TURNS_LEFT.set(TURNS);
}

/// One turn of a `while`, or one call of a function that can reach itself.
pub fn turn() -> R<()> {
    match TURNS_LEFT.get().checked_sub(1) {
        Some(left) => {
            TURNS_LEFT.set(left);
            Ok(())
        }
        None => Err(stop("E-RUNTIME", "the evaluation budget ran out (a loop that does not end?)")),
    }
}

/// A call that is open: dropped when it returns.
#[derive(Debug)]
#[must_use]
pub struct Nested(());

impl Drop for Nested {
    fn drop(&mut self) {
        CALLS_LEFT.set(CALLS_LEFT.get() + 1);
    }
}

/// Enters a function that can reach itself.
pub fn nested() -> R<Nested> {
    turn()?;
    match CALLS_LEFT.get().checked_sub(1) {
        Some(left) => {
            CALLS_LEFT.set(left);
            Ok(Nested(()))
        }
        None => Err(stop("E-RUNTIME", "the calls are nested too deep (a recursion that does not end?)")),
    }
}
