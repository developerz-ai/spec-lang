//! What follows one call: everything that waits runs, and what that causes, until nothing does or there is no end to it.

use crate::error::Halted;
use crate::interp::Interp;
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

impl Interp<'_> {
    /// Run everything that waits, and what that causes, until nothing does. Time does not move.
    pub(crate) fn settle(&mut self) -> Halted<()> {
        self.settle_after(&mut Follows::default())
    }

    /// The same, as more of what follows a call.
    pub(super) fn settle_after(&mut self, call: &mut Follows) -> Halted<()> {
        loop {
            let n = u32::try_from(self.waiting()).unwrap_or(u32::MAX);
            if n == 0 {
                return Ok(());
            }
            let which = self.machine.picks.pick(n) as usize;
            self.counts(call)?;
            let who = if call.turns > MOST - LAST { self.ready(which) } else { None };
            let before = self.under_way();
            self.run_ready(which)?;
            self.steps_fit()?;
            if let Some(who) = who
                && self.under_way() >= before
            {
                call.going.insert(self.prog.qualified(&self.prog.rule(who.rule()).info));
            }
        }
    }

    /// One turn more, or an answer to a call that nothing ever ends.
    pub(super) fn counts(&self, call: &mut Follows) -> Halted<()> {
        if call.turns < MOST {
            call.turns += 1;
            return Ok(());
        }
        Err(Diag::new(Severity::Error, "E-RUNTIME", endless(&call.going)).with_limit(Limit::Turns).into())
    }
}
