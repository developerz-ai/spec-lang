//! What follows one call: everything that waits runs, and what that causes, until nothing does or there is no end to it.

use super::machine::{Halted, Machine};
use super::value::Value;
use spec_lang_diag::{Diag, Limit, Severity};
use spec_lang_world::turns::{LAST, MOST, endless};
use std::collections::BTreeSet;

/// The turns since the call.
#[derive(Debug, Default)]
pub(super) struct Follows {
    turns: u32,
    /// Whose turn among the last left as much under way as there was.
    going: BTreeSet<String>,
}

impl<'l> Machine<'l> {
    /// Runs what waits, and what that causes, until nothing does. Time does not move.
    pub(super) fn settle(&mut self) -> Halted<'l, ()> {
        self.settle_after(&mut Follows::default())
    }

    /// The same, as more of what follows a call.
    pub(super) fn settle_after(&mut self, call: &mut Follows) -> Halted<'l, ()> {
        let Some(k) = self.kernel() else { return Ok(()) };
        loop {
            let ready = self.ready()?;
            if ready.is_empty() {
                return Ok(());
            }
            let turn = &ready[self.pick(ready.len())];
            self.counts(call)?;
            if call.turns <= MOST - LAST {
                self.perform(turn)?;
                self.steps_fit()?;
                continue;
            }
            let who = self.call_fn(k.who, vec![Some(turn.clone())])?;
            let before = self.call_fn(k.unfinished, Vec::new())?;
            self.perform(turn)?;
            self.steps_fit()?;
            if let Value::Text(who) = who
                && self.call_fn(k.unfinished, Vec::new())? >= before
            {
                call.going.insert(who.to_string());
            }
        }
    }

    /// One turn more, or an answer to a call that nothing ever ends.
    pub(super) fn counts(&self, call: &mut Follows) -> Halted<'l, ()> {
        if call.turns < MOST {
            call.turns += 1;
            return Ok(());
        }
        Err(Diag::new(Severity::Error, "E-RUNTIME", endless(&call.going)).with_limit(Limit::Turns).into())
    }
}
