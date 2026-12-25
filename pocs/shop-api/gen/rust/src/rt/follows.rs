//! How much may follow one call, and what is said of a program that goes on without an end.

use super::{R, stop};
use std::collections::BTreeSet;

/// The most turns that may follow one call.
const MOST: u32 = 100_000;
/// Who keeps it going is asked in so many turns at the end. A circle comes round in them.
const LAST: u32 = 1_000;

/// What follows one call: each turn, and what falls due while the call waits.
#[derive(Clone, Debug, Default)]
pub struct Follows {
    turns: u32,
    /// Whose turn among the last left as much under way as there was.
    going: BTreeSet<String>,
}

impl Follows {
    /// One turn more, or an answer to a call that nothing ever ends. Whether it is one of the last.
    pub fn turn(&mut self) -> R<bool> {
        if self.turns == MOST {
            return Err(stop("E-RUNTIME", format!("{}: {MOST} turns followed one call", self.endless())));
        }
        self.turns += 1;
        Ok(self.turns > MOST - LAST)
    }

    pub fn goes_on(&mut self, who: String) {
        self.going.insert(who);
    }

    fn endless(&self) -> String {
        let names: Vec<String> = self.going.iter().map(|name| format!("`{name}`")).collect();
        match names.split_last() {
            None => "what waits does not come to an end".to_string(),
            Some((one, [])) => format!("{one} starts again and again"),
            Some((last, others)) => format!("{} and {last} start each other again and again", others.join(", ")),
        }
    }
}
