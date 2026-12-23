//! A binder's body at given values.

use crate::fault::Fault;
use crate::term::{Bank, Op, Term, TermId};
use std::collections::BTreeMap;

/// `body` with `with[n]` for `Bound(n)`, counted from outside the body.
///
/// Every value in `with` must be closed. Then it means the same under any
/// binder of the body, so nothing is renamed or shifted and no variable can
/// be captured.
pub(crate) fn open(bank: &mut Bank, body: TermId, with: &[TermId]) -> Result<TermId, Fault> {
    for &value in with {
        bank.closed(value)?;
    }
    // A subterm's result depends on how many binders of the body are around it.
    let mut done: BTreeMap<(TermId, u32), TermId> = BTreeMap::new();
    let mut work = vec![(body, 0)];
    while let Some(&at) = work.last() {
        let (id, depth) = at;
        if done.contains_key(&at) {
            work.pop();
            continue;
        }
        let entry = bank.entry(id)?;
        if entry.loose.last().is_none_or(|&(n, _)| n < depth) {
            done.insert(at, id);
            continue;
        }
        if let Op::Bound(n, sort) = entry.term.op {
            // `n >= depth`, by the test above.
            let value = *with.get((n - depth) as usize).ok_or(Fault::Loose(id))?;
            if bank.sort_of(value)? != sort {
                return Err(Fault::IllSorted);
            }
            done.insert(at, value);
            continue;
        }
        let Term { op, args } = entry.term.clone();
        let inside = depth.checked_add(bank.binds(&entry.term)?.len() as u32).ok_or(Fault::TooMany)?;
        let unbound = bank.unbound_args(&entry.term).len();
        let parts: Vec<(TermId, u32)> =
            args.iter().enumerate().map(|(n, &a)| (a, if n < unbound { depth } else { inside })).collect();
        let mut ready = Vec::new();
        for part in &parts {
            match done.get(part) {
                Some(&result) => ready.push(result),
                None => work.push(*part),
            }
        }
        if ready.len() == parts.len() {
            let result = bank.add(op, &ready)?;
            done.insert(at, result);
        }
    }
    done.get(&(body, 0)).copied().ok_or(Fault::NoTerm(body))
}
