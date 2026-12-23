//! What a trace hands to a parameter `own T`: a value of the ledger of `T`, which somebody owns, never one that was made
//! up. A rule that wants more of them than there are is not called.

use super::value::Value;
use crate::Lir;
use spec_lang_ir::{RuleId, StateId};
use spec_lang_world::Rng;
use std::borrow::Cow;
use std::collections::BTreeMap;

/// The ledgers that `rule` takes a value from, each with the place of the parameter.
fn wanted(lir: &Lir, rule: RuleId) -> impl Iterator<Item = (usize, StateId)> {
    lir.rule(rule).params.iter().enumerate().filter_map(|(i, p)| Some((i, p.owned?)))
}

/// What a ledger holds that a call has not taken yet.
type Left<'l> = BTreeMap<StateId, Vec<Value<'l>>>;

fn left<'l, 'a>(all: &'a mut Left<'l>, world: &[Value<'l>], ledger: StateId) -> &'a mut Vec<Value<'l>> {
    all.entry(ledger).or_insert_with(|| match world.get(ledger.index()) {
        Some(Value::List(owned)) => owned.to_vec(),
        _ => Vec::new(),
    })
}

/// Those of `rules` for which `world` has every owned value they want.
pub(super) fn callable<'r>(lir: &Lir, rules: &'r [RuleId], world: &[Value<'_>]) -> Cow<'r, [RuleId]> {
    let enough = |r: &RuleId| {
        let mut all = Left::new();
        wanted(lir, *r).all(|(_, ledger)| left(&mut all, world, ledger).pop().is_some())
    };
    if rules.iter().all(enough) {
        return Cow::Borrowed(rules);
    }
    Cow::Owned(rules.iter().copied().filter(enough).collect())
}

/// One value for each of them, by the place of its parameter, no owned value twice.
pub(super) fn draw<'l>(lir: &Lir, rule: RuleId, world: &[Value<'l>], rng: &mut Rng) -> BTreeMap<usize, Value<'l>> {
    let (mut all, mut out) = (Left::new(), BTreeMap::new());
    for (i, ledger) in wanted(lir, rule) {
        let owned = left(&mut all, world, ledger);
        let at = usize::try_from(rng.below(owned.len().max(1) as u64)).unwrap_or(0);
        if at < owned.len() {
            out.insert(i, owned.remove(at));
        }
    }
    out
}

/// Whether somebody owns each value that `args` hands on, one owner each: a call that another run made may hand on what
/// has ended in this one.
pub(super) fn are_owned<'l>(lir: &Lir, rule: RuleId, args: &[Value<'l>], world: &[Value<'l>]) -> bool {
    let mut all = Left::new();
    wanted(lir, rule).all(|(i, ledger)| {
        let owned = left(&mut all, world, ledger);
        let at = args.get(i).and_then(|v| owned.iter().position(|x| x == v));
        at.map(|at| owned.remove(at)).is_some()
    })
}
