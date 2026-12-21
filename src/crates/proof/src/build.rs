//! Shorthands for [`Bank::add`], for the rules and for whoever writes terms.

use crate::fault::Fault;
use crate::term::{Bank, Op, TermId};

impl Bank {
    pub fn int(&mut self, n: i128) -> Result<TermId, Fault> {
        self.add(Op::Int(n), &[])
    }

    pub fn not(&mut self, a: TermId) -> Result<TermId, Fault> {
        self.add(Op::Not, &[a])
    }

    pub fn and(&mut self, all: &[TermId]) -> Result<TermId, Fault> {
        self.add(Op::And, all)
    }

    pub fn or(&mut self, any: &[TermId]) -> Result<TermId, Fault> {
        self.add(Op::Or, any)
    }

    pub fn eq(&mut self, a: TermId, b: TermId) -> Result<TermId, Fault> {
        self.add(Op::Eq, &[a, b])
    }

    pub fn ite(&mut self, c: TermId, a: TermId, b: TermId) -> Result<TermId, Fault> {
        self.add(Op::Ite, &[c, a, b])
    }

    pub fn le(&mut self, a: TermId, b: TermId) -> Result<TermId, Fault> {
        self.add(Op::Le, &[a, b])
    }

    /// `a < b`, as `a + 1 <= b`.
    pub fn less(&mut self, a: TermId, b: TermId) -> Result<TermId, Fault> {
        let one = self.int(1)?;
        let next = self.sum(&[a, one])?;
        self.le(next, b)
    }

    pub fn sum(&mut self, all: &[TermId]) -> Result<TermId, Fault> {
        self.add(Op::Add, all)
    }

    pub fn scale(&mut self, by: i128, a: TermId) -> Result<TermId, Fault> {
        self.add(Op::Scale(by), &[a])
    }

    pub fn has(&mut self, of: TermId, member: TermId) -> Result<TermId, Fault> {
        self.add(Op::Has, &[of, member])
    }

    pub fn get(&mut self, map: TermId, key: TermId) -> Result<TermId, Fault> {
        self.add(Op::Get, &[map, key])
    }
}
