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
    let log = m.undo_log();
    let mark = log.writes.len();
    log.open += 1;
    let result = step(m);
    let log = m.undo_log();
    log.open -= 1;
    match &result {
        // An outer step may still have to put these back.
        Ok(_) if log.open > 0 => {}
        Ok(_) => log.writes.clear(),
        Err(_) => {
            for undo in log.writes.split_off(mark).into_iter().rev() {
                m.put_back(undo).map_err(|_| stop("E-RUNTIME", "a refused step could not be undone"))?;
            }
        }
    }
    result
}

/// Puts a map's entry back: the value a key had, or its absence.
pub fn entry<K: Ord, V>(map: &mut BTreeMap<K, V>, key: K, old: Option<V>) {
    match old {
        Some(value) => map.insert(key, value),
        None => map.remove(&key),
    };
}
