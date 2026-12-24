//! What makes a step all or nothing: each write leaves behind what puts it back, and a step that ends without a value
//! puts its writes back, the last one first.

use super::program::Program;
use super::{R, stop};
use std::collections::BTreeMap;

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
