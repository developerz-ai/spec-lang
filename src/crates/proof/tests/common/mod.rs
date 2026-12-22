//! What the kernel's tests share: shorthands to write terms, a reference
//! model that evaluates them, a writer of certificates, laws with their
//! certificates, and random problems.
#![allow(dead_code)] // each test file uses a part

pub mod laws;
pub mod model;
pub mod proof;
pub mod random;

use spec_lang_proof::{Bank, Budget, ConId, Op, Sort, SortId, TermId};

/// For a test that is not about the budget, and tries many steps on one branch.
pub const PLENTY: Budget = Budget { cells: u64::MAX, visits: u64::MAX };

/// Terms without the `Result`: a test that writes an ill-sorted one is wrong.
pub trait Terms {
    fn bank(&mut self) -> &mut Bank;

    fn t(&mut self, op: Op, args: &[TermId]) -> TermId {
        self.bank().add(op, args).unwrap()
    }
    fn sort(&mut self, sort: Sort) -> SortId {
        self.bank().sort(sort).unwrap()
    }
    /// A data sort with these constructors.
    fn data(&mut self, cons: &[&[SortId]]) -> (SortId, Vec<ConId>) {
        let sort = self.bank().declare().unwrap();
        let cons = self.bank().define(sort, cons).unwrap();
        (sort, cons)
    }
    fn var(&mut self, n: u32, sort: SortId) -> TermId {
        self.t(Op::Var(n, sort), &[])
    }
    fn bound(&mut self, n: u32, sort: SortId) -> TermId {
        self.t(Op::Bound(n, sort), &[])
    }
    fn int(&mut self, n: i128) -> TermId {
        self.t(Op::Int(n), &[])
    }
    fn eq(&mut self, a: TermId, b: TermId) -> TermId {
        self.t(Op::Eq, &[a, b])
    }
    fn not(&mut self, a: TermId) -> TermId {
        self.t(Op::Not, &[a])
    }
    fn and(&mut self, all: &[TermId]) -> TermId {
        self.t(Op::And, all)
    }
    fn or(&mut self, any: &[TermId]) -> TermId {
        self.t(Op::Or, any)
    }
    fn implies(&mut self, a: TermId, b: TermId) -> TermId {
        let not = self.not(a);
        self.or(&[not, b])
    }
    fn ite(&mut self, c: TermId, a: TermId, b: TermId) -> TermId {
        self.t(Op::Ite, &[c, a, b])
    }
    fn le(&mut self, a: TermId, b: TermId) -> TermId {
        self.t(Op::Le, &[a, b])
    }
    fn less(&mut self, a: TermId, b: TermId) -> TermId {
        let next = self.plus(a, 1);
        self.le(next, b)
    }
    fn add(&mut self, a: TermId, b: TermId) -> TermId {
        self.t(Op::Add, &[a, b])
    }
    fn plus(&mut self, a: TermId, n: i128) -> TermId {
        let n = self.int(n);
        self.add(a, n)
    }
    fn minus(&mut self, a: TermId, b: TermId) -> TermId {
        let less = self.t(Op::Scale(-1), &[b]);
        self.add(a, less)
    }
    fn con(&mut self, con: ConId, fields: &[TermId]) -> TermId {
        self.t(Op::Con(con), fields)
    }
    fn sel(&mut self, con: ConId, n: u32, of: TermId) -> TermId {
        self.t(Op::Sel(con, n), &[of])
    }
    fn has(&mut self, of: TermId, member: TermId) -> TermId {
        self.t(Op::Has, &[of, member])
    }
    fn get(&mut self, map: TermId, key: TermId) -> TermId {
        self.t(Op::Get, &[map, key])
    }
    fn store(&mut self, map: TermId, key: TermId, value: TermId) -> TermId {
        self.t(Op::Store, &[map, key, value])
    }
    fn remove(&mut self, map: TermId, key: TermId) -> TermId {
        self.t(Op::Remove, &[map, key])
    }
    fn empty(&mut self, sort: SortId) -> TermId {
        self.t(Op::Empty(sort), &[])
    }
    fn agg(&mut self, over: TermId, weight: TermId) -> TermId {
        self.t(Op::Agg, &[over, weight])
    }
    fn forall(&mut self, sort: SortId, body: TermId) -> TermId {
        self.t(Op::Forall(sort), &[body])
    }
    fn exists(&mut self, sort: SortId, body: TermId) -> TermId {
        self.t(Op::Exists(sort), &[body])
    }
    /// 1 where the condition holds, else 0: the weight of a count.
    fn one_if(&mut self, c: TermId) -> TermId {
        let (one, zero) = (self.int(1), self.int(0));
        self.ite(c, one, zero)
    }
}
