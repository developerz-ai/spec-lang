//! What makes a step all or nothing: each write leaves behind what puts it back, and a step that ends without a value
//! puts its writes back, the last one first.

use super::program::Program;
use super::{R, stop};
use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// The writes of the steps that are open, oldest first.
#[derive(Clone, Debug)]
pub struct Log<U> {
    writes: Vec<U>,
    open: u32,
}

impl<U> Default for Log<U> {
    fn default() -> Self {
        Log { writes: Vec::new(), open: 0 }
    }
}

impl<U> Log<U> {
    /// A write was made: remembered while a step is open, for no other could put it back.
    pub fn push(&mut self, undo: U) {
        if self.open > 0 {
            self.writes.push(undo);
        }
    }
}

/// One atomic step: on a refusal or any other halt, every state and handler is what it was before the step.
pub fn atomic<P: Program, T>(m: &mut P, step: impl FnOnce(&mut P) -> R<T>) -> R<T> {
    let mark = open(m);
    let result = step(m);
    close(m, mark, result.is_ok())?;
    result
}

/// The same for whoever has others to serve: a panic in it ends the step and nothing else, as a stop.
pub fn caught<P: Program, T>(m: &mut P, step: impl FnOnce(&mut P) -> R<T>) -> R<T> {
    let mark = open(m);
    let depth = m.undo_log().open;
    let result = catch_unwind(AssertUnwindSafe(|| step(m))).unwrap_or_else(|_| Err(stop("E-RUNTIME", "a panic")));
    // The steps within it that a panic went through have not ended theirs.
    m.undo_log().open = depth;
    close(m, mark, result.is_ok())?;
    result
}

/// A step that is put back even when it ends well, as one that lost a race is.
pub fn undone<P: Program, T>(m: &mut P, step: impl FnOnce(&mut P) -> R<T>) -> R<()> {
    let mark = open(m);
    let result = step(m);
    close(m, mark, false)?;
    result.map(|_| ())
}

/// Begins a step: where its writes begin.
pub fn open<P: Program>(m: &mut P) -> usize {
    let log = m.undo_log();
    log.open += 1;
    log.writes.len()
}

/// Ends the step whose writes begin at `mark`: they stand, or are put back.
pub fn close<P: Program>(m: &mut P, mark: usize, stands: bool) -> R<()> {
    let log = m.undo_log();
    log.open -= 1;
    if !stands {
        for undo in log.writes.split_off(mark).into_iter().rev() {
            m.put_back(undo).map_err(|_| stop("E-RUNTIME", "a refused step could not be undone"))?;
        }
    } else if log.open == 0 {
        log.writes.clear();
    }
    Ok(())
}

/// Puts a map's entry back: the value a key had, or its absence.
pub fn entry<K: Ord, V>(map: &mut BTreeMap<K, V>, key: K, old: Option<V>) {
    match old {
        Some(value) => map.insert(key, value),
        None => map.remove(&key),
    };
}
