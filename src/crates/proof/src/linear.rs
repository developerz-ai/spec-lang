//! Integer terms as `c1*x1 + ... + cn*xn + c`, where an `x` is any integer
//! term that is not itself a constant, a sum or a multiple.

use crate::budget::spend;
use crate::fault::Fault;
use crate::term::{Bank, Op, TermId};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Linear {
    /// No coefficient is 0, so two equal sums are equal maps.
    pub atoms: BTreeMap<TermId, i128>,
    pub constant: i128,
}

impl Linear {
    /// Adds `by * term`.
    ///
    /// The greatest id is unfolded first. An argument's id is below its
    /// term's, so a term is met once, with its whole coefficient, however
    /// many sums share it.
    fn add(&mut self, bank: &Bank, term: TermId, by: i128, visits: &mut u64) -> Result<(), Fault> {
        let mut work = BTreeMap::from([(term, by)]);
        while let Some((id, by)) = work.pop_last() {
            let term = bank.term(id)?;
            spend(visits, 1 + term.args.len())?;
            match (&term.op, term.args.as_slice()) {
                (Op::Int(n), _) => self.constant = plus(self.constant, times(*n, by)?)?,
                (Op::Add, all) => {
                    for &a in all {
                        bump(&mut work, a, by)?;
                    }
                }
                (Op::Scale(n), &[a]) => bump(&mut work, a, times(*n, by)?)?,
                _ => bump(&mut self.atoms, id, by)?,
            }
        }
        Ok(())
    }

    /// Adds `by * (left - right)`.
    pub fn add_difference(&mut self, bank: &Bank, of: [TermId; 2], by: i128, visits: &mut u64) -> Result<(), Fault> {
        let [left, right] = of;
        self.add(bank, left, by, visits)?;
        self.add(bank, right, times(by, -1)?, visits)
    }
}

fn bump(into: &mut BTreeMap<TermId, i128>, id: TermId, by: i128) -> Result<(), Fault> {
    let sum = plus(into.remove(&id).unwrap_or(0), by)?;
    if sum != 0 {
        into.insert(id, sum);
    }
    Ok(())
}

pub(crate) fn plus(a: i128, b: i128) -> Result<i128, Fault> {
    a.checked_add(b).ok_or(Fault::Overflow)
}

pub(crate) fn times(a: i128, b: i128) -> Result<i128, Fault> {
    a.checked_mul(b).ok_or(Fault::Overflow)
}
