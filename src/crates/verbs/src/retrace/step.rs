//! A call of a log that was made. It does not say what the store was, for each store may be another whole one: whoever
//! needs that makes the calls before it once more.

use crate::gave::{Gave, made};
use spec_lang_engine::{Drawn, Interp, Value, World};
use spec_lang_ir::{DeclRef, RuleId};
use std::rc::Rc;

pub(super) struct Step {
    pub line: usize,
    /// `board.done(7)`.
    pub call: String,
    pub rule: RuleId,
    pub args: Vec<Value>,
    /// The time of the call.
    pub now: i128,
    /// How far the sources of fresh values had got: a default that was left out may have drawn one.
    drawn: Drawn,
}

impl Step {
    /// One that is made in `world` next.
    pub fn here(world: &World, line: usize, call: String, rule: RuleId, args: Vec<Value>) -> Step {
        Step { line, call, rule, args, now: world.now, drawn: world.flight.drawn }
    }

    /// `world`, as the calls before it left it, becomes the one that it was made in.
    pub fn stand(&self, world: &mut World) {
        world.now = self.now;
        if world.flight.drawn != self.drawn {
            Rc::make_mut(&mut world.flight).drawn = self.drawn;
        }
    }

    /// Makes it where `it` stands behind the calls before it. `None`: nobody calls its rule.
    pub fn again(&self, it: &mut Interp<'_>) -> Option<Gave> {
        self.stand(&mut it.world);
        let before = it.world.clone();
        let gave = made(it, DeclRef::Rule(self.rule), self.args.iter().cloned().map(Some).collect())?;
        if gave.is_silent() {
            // It changed nothing.
            it.world = before;
        }
        #[cfg(test)]
        held::see(&it.world);
        Some(gave)
    }
}

/// How many stores are held at once.
#[cfg(test)]
pub(super) mod held {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::collections::BTreeMap;
    use std::rc::Weak;

    type Entries = BTreeMap<Value, Value>;

    thread_local! {
        /// The maps that calls left behind, for as long as somebody holds them.
        static ALL: RefCell<Vec<Weak<Entries>>> = const { RefCell::new(Vec::new()) };
        static MOST: Cell<usize> = const { Cell::new(0) };
    }

    pub fn see(world: &World) {
        ALL.with_borrow_mut(|all| {
            all.retain(|map| map.strong_count() > 0);
            for state in &world.states {
                if let Value::Map(map) = state
                    && !all.iter().any(|seen| seen.as_ptr() == Rc::as_ptr(map))
                {
                    all.push(Rc::downgrade(map));
                }
            }
            MOST.set(MOST.get().max(all.len()));
        });
    }

    /// The most maps there were at once since somebody asked.
    pub fn most() -> usize {
        MOST.replace(0)
    }
}
