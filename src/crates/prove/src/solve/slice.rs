//! One question as a problem of the kernel's: only the terms it speaks of, in a bank of their own. **Trusted**: what is
//! copied here is what is proved.

use spec_lang_proof::{Bank, ConId, Fault, Op, Problem, Sort, SortId, TermId};
use std::collections::{BTreeMap, BTreeSet};

/// Whether `goal` follows from what is known.
#[derive(Clone, Debug)]
pub struct Asked<'a> {
    pub bank: &'a Bank,
    pub known: &'a [TermId],
    pub goal: TermId,
}

/// How far from the goal the facts of each round are at most. Two facts are neighbours when they share a variable or a
/// value made by a function.
const ROUNDS: [usize; 4] = [1, 2, 4, usize::MAX];

impl Asked<'_> {
    /// The facts of each round, by number.
    pub(super) fn rounds(&self, looks: &mut u64) -> Vec<Vec<usize>> {
        let names: Vec<BTreeSet<TermId>> = self.known.iter().map(|&t| names_in(self.bank, t, looks)).collect();
        let mut far = vec![usize::MAX; self.known.len()];
        let mut reached = names_in(self.bank, self.goal, looks);
        for step in 1..=self.known.len() + 1 {
            let mut new = BTreeSet::new();
            for (i, names) in names.iter().enumerate() {
                if far[i] == usize::MAX && !names.is_disjoint(&reached) {
                    far[i] = step;
                    new.extend(names.iter().copied());
                }
            }
            if new.is_empty() {
                break;
            }
            reached.extend(new);
        }
        let round = |most: usize| (0..self.known.len()).filter(|&i| far[i] <= most).collect();
        ROUNDS.iter().map(|&most| round(most)).collect()
    }

    /// The problem of the goal and these facts, with the number of each hypothesis among the known.
    pub(super) fn problem(&self, facts: &[usize]) -> Result<(Problem, Vec<usize>), Fault> {
        let mut bank = skeleton(self.bank)?;
        let mut done = BTreeMap::from([(Bank::TRUE, Bank::TRUE), (Bank::FALSE, Bank::FALSE)]);
        let mut hyps = Vec::with_capacity(facts.len());
        let mut known = Vec::with_capacity(facts.len());
        for &i in facts {
            if self.known[i] != Bank::TRUE {
                hyps.push(copy(self.bank, &mut bank, self.known[i], &mut done)?);
                known.push(i);
            }
        }
        let goal = copy(self.bank, &mut bank, self.goal, &mut done)?;
        Ok((Problem { bank, hyps, goal }, known))
    }
}

/// The variables and the values of functions in a term.
fn names_in(bank: &Bank, t: TermId, looks: &mut u64) -> BTreeSet<TermId> {
    let mut out = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut work = vec![t];
    while let Some(t) = work.pop() {
        if !seen.insert(t) {
            continue;
        }
        let Ok(term) = bank.term(t) else { continue };
        if matches!(term.op, Op::Var(..) | Op::App(..)) {
            out.insert(t);
        }
        work.extend(&term.args);
    }
    *looks = looks.saturating_sub(seen.len() as u64);
    out
}

/// A bank with the same sorts and constructors under the same numbers, and no term.
fn skeleton(of: &Bank) -> Result<Bank, Fault> {
    let mut bank = Bank::new();
    let mut datas: Vec<(SortId, Vec<ConId>)> = Vec::new();
    for n in 2.. {
        let id = SortId(n);
        let Ok(sort) = of.sort_at(id) else { break };
        let new = match sort {
            Sort::Data(_) => {
                datas.push((id, of.cons_of(id)?.to_vec()));
                bank.declare()?
            }
            other => bank.sort(other.clone())?,
        };
        if new != id {
            return Err(Fault::NoSort(id));
        }
    }
    // Constructors are numbered in the order of their definitions.
    datas.sort_by_key(|(_, cons)| cons.first().copied());
    for (sort, cons) in datas {
        let fields = cons.iter().map(|&c| of.fields_of(c)).collect::<Result<Vec<_>, _>>()?;
        if bank.define(sort, &fields)? != cons {
            return Err(Fault::Redefined(sort));
        }
    }
    Ok(bank)
}

/// The term `t` of `from`, in `to`.
fn copy(from: &Bank, to: &mut Bank, t: TermId, done: &mut BTreeMap<TermId, TermId>) -> Result<TermId, Fault> {
    let mut work = vec![t];
    while let Some(&t) = work.last() {
        if done.contains_key(&t) {
            work.pop();
            continue;
        }
        let term = from.term(t)?;
        let mut args = Vec::with_capacity(term.args.len());
        for a in &term.args {
            match done.get(a) {
                Some(&new) => args.push(new),
                None => work.push(*a),
            }
        }
        if args.len() == term.args.len() {
            let new = to.add(term.op.clone(), &args)?;
            done.insert(t, new);
            work.pop();
        }
    }
    done.get(&t).copied().ok_or(Fault::NoTerm(t))
}
