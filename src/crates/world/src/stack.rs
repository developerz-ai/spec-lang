//! How deep an evaluation may nest, and the stack it needs for that. Both
//! evaluators walk a tree, so a recursive program recurses here; past the
//! limit it is an `E-RUNTIME` like any other, never a crash of the tool.

use std::cell::Cell;
use std::io;
use std::panic::resume_unwind;
use std::thread::{Builder, Scope, ScopedJoinHandle, scope};

/// Nested evaluations before `E-RUNTIME`, on a thread of [`with_stack`] or
/// [`crate::parallel::first_failure`].
pub const MAX_DEPTH: u32 = 30_000;

/// The same on any other thread, whose stack may be the 2 MB of a test.
const PLAIN_DEPTH: u32 = 150;

/// The stack of a thread that evaluates [`MAX_DEPTH`] deep: 17 KB for each
/// evaluation. The most one needed over the recursions of
/// `crates/lir/tests/depth.rs` was 2.7 KB in a release build and 3.7 KB in a
/// test build (peak memory of the process, x86-64, one run each). It is
/// address space: a page is used once it is touched.
const STACK: usize = 512 << 20;

thread_local! {
    static LIMIT: Cell<u32> = const { Cell::new(PLAIN_DEPTH) };
}

/// Nested evaluations this thread has room for.
pub fn depth_limit() -> u32 {
    LIMIT.get()
}

/// How far an evaluation came that needs more.
pub fn nested() -> String {
    format!("the evaluation is nested {} deep", depth_limit())
}

/// What is said of it where nobody knows which calls it was in.
pub fn too_deep() -> String {
    format!("{} (a recursion that does not end?)", nested())
}

/// Run `f` where an evaluation may nest [`MAX_DEPTH`] deep: here, when this
/// is such a thread, else on one of its own. A host that refuses the thread
/// gets `f` on this one, with the smaller limit.
pub fn with_stack<T: Send>(f: impl Fn() -> T + Sync) -> T {
    if LIMIT.get() == MAX_DEPTH {
        return f();
    }
    scope(|s| match spawn(s, &f) {
        Ok(thread) => join(thread),
        Err(_) => f(),
    })
}

/// What a thread of [`spawn`] gave; its panic goes on here.
pub(crate) fn join<T>(thread: ScopedJoinHandle<'_, T>) -> T {
    thread.join().unwrap_or_else(|panic| resume_unwind(panic))
}

/// A thread of `s` with the deep stack. Whoever begins one keeps it and [`join`]s it, also where the scope would wait:
/// to drop it detaches the thread, and glibc then reads from the thread's own memory, which is gone when it has just
/// ended (sourceware bug 19951). A stack of this size is given back at once, so that was a crash without a word.
pub(crate) fn spawn<'s, T: Send + 's>(
    s: &'s Scope<'s, '_>,
    f: impl FnOnce() -> T + Send + 's,
) -> io::Result<ScopedJoinHandle<'s, T>> {
    Builder::new().stack_size(STACK).spawn_scoped(s, move || {
        LIMIT.set(MAX_DEPTH);
        f()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limit_belongs_to_the_thread() {
        assert_eq!(depth_limit(), PLAIN_DEPTH);
        assert_eq!(with_stack(|| (depth_limit(), with_stack(depth_limit))), (MAX_DEPTH, MAX_DEPTH));
        assert_eq!(depth_limit(), PLAIN_DEPTH);
    }

    #[test]
    #[should_panic(expected = "from inside")]
    fn a_panic_comes_through() {
        with_stack(|| assert_eq!(1, 2, "from inside"));
    }
}
