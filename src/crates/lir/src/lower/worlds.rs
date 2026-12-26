//! What two items of one `@given` say differently as far as it is known before anything runs: what a place inside a state
//! holds. What two tests leave in the states and in the handlers is asked when they have run (`expand/given.rs`,
//! `eval/run.rs`).

use crate::eval::{Env, Machine};
use crate::node::PlaceRoot;
use crate::program::*;
use spec_lang_diag::Diag;

/// Refuses each `@given` whose items give one place twice, `E-WORLD`.
pub(super) fn settle(lir: &Lir) -> Result<(), Vec<Diag>> {
    // A program that does not start says so in each of its checks.
    let Ok(mut m) = Machine::new(lir) else { return Ok(()) };
    let all = lir.tests.iter().map(|t| (&t.info, &t.given)).chain(lir.laws.iter().map(|l| (&l.info, &l.given)));
    let errors: Vec<Diag> = all.filter_map(|(info, given)| given_twice(&mut m, info, given)).collect();
    if errors.is_empty() { Ok(()) } else { Err(errors) }
}

/// A place inside a state that an item gives and a later one gives anew.
fn given_twice<'l>(m: &mut Machine<'l>, info: &Info, given: &'l [Given]) -> Option<Diag> {
    let mut before = Vec::new();
    for g in given {
        let Given::Place { place, value } = g else { continue };
        let PlaceRoot::State(state) = place.root else { continue };
        if place.path.is_empty() {
            continue;
        }
        // A key without a value stops the test, which says so.
        let keys = m.keys(&mut Env::default(), place).ok()?;
        if before.iter().any(|(s, k): &(_, Vec<_>)| *s == state && k.starts_with(&keys)) {
            let what = format!("two items of the `@given` give one place of `{}`", m.lir.state(state).info.qualified);
            return Some(Diag::error("E-WORLD", value.span, what).with_decl(info.qualified.clone()));
        }
        before.push((state, keys));
    }
    None
}
