//! `term.rs` against the reference model of the kernel: what a constructor works out at once is worth what the plain
//! operators are worth, on random terms and random values.
#![allow(clippy::unwrap_used, clippy::panic, clippy::expect_used, dead_code)]

#[path = "../../proof/tests/common/model.rs"]
mod model;

use model::{Model, domain};
use spec_lang_proof::{Bank, Op, Sort, SortId, TermId};
use spec_lang_prove::term::Terms;
use spec_lang_world::Rng;
use std::collections::BTreeMap;

/// The sorts of the test, and a constructor each way.
struct World {
    terms: Terms,
    map: SortId,
    seq: SortId,
    data: SortId,
    some: spec_lang_proof::ConId,
    none: spec_lang_proof::ConId,
    vars: BTreeMap<SortId, Vec<TermId>>,
}

fn world() -> World {
    let mut terms = Terms::default();
    let map = terms.bank.sort(Sort::Map(Bank::INT, Bank::INT)).unwrap();
    let seq = terms.bank.sort(Sort::Seq(Bank::INT)).unwrap();
    let data = terms.bank.declare().unwrap();
    let cons = terms.bank.define(data, &[&[Bank::INT], &[]]).unwrap();
    let mut vars = BTreeMap::new();
    for sort in [Bank::BOOL, Bank::INT, map, seq, data] {
        vars.insert(sort, (0..3).map(|_| terms.var(sort).unwrap()).collect());
    }
    World { terms, map, seq, data, some: cons[0], none: cons[1], vars }
}

/// The same term twice: from the plain operators, and from the constructors.
type Pair = (TermId, TermId);

impl World {
    fn plain(&mut self, op: Op, args: &[TermId]) -> TermId {
        self.terms.bank.add(op, args).unwrap()
    }

    fn make(&mut self, rng: &mut Rng, sort: SortId, depth: u32) -> Pair {
        if depth == 0 || rng.chance(1, 6) {
            return self.leaf(rng, sort);
        }
        let d = depth - 1;
        if rng.chance(1, 7) {
            let (c, a, b) = (self.make(rng, Bank::BOOL, d), self.make(rng, sort, d), self.make(rng, sort, d));
            return (self.plain(Op::Ite, &[c.0, a.0, b.0]), self.terms.ite(c.1, a.1, b.1).unwrap());
        }
        match sort {
            Bank::BOOL => self.truth(rng, d),
            Bank::INT => self.number(rng, d),
            s if s == self.map => {
                let (m, k) = (self.make(rng, s, d), self.make(rng, Bank::INT, d));
                if rng.chance(1, 3) {
                    return (self.plain(Op::Remove, &[m.0, k.0]), self.terms.remove(m.1, k.1).unwrap());
                }
                let v = self.make(rng, Bank::INT, d);
                (self.plain(Op::Store, &[m.0, k.0, v.0]), self.terms.store(m.1, k.1, v.1).unwrap())
            }
            s if s == self.seq => {
                let a = self.make(rng, s, d);
                if rng.chance(1, 3) {
                    let b = self.make(rng, s, d);
                    return (self.plain(Op::Concat, &[a.0, b.0]), self.terms.concat(a.1, b.1).unwrap());
                }
                let x = self.make(rng, Bank::INT, d);
                (self.plain(Op::Push, &[a.0, x.0]), self.terms.push(a.1, x.1).unwrap())
            }
            _ => {
                let x = self.make(rng, Bank::INT, d);
                (self.plain(Op::Con(self.some), &[x.0]), self.terms.con(self.some, &[x.1]).unwrap())
            }
        }
    }

    fn leaf(&mut self, rng: &mut Rng, sort: SortId) -> Pair {
        if rng.chance(2, 3) {
            let v = *rng.pick(&self.vars[&sort]).unwrap();
            return (v, v);
        }
        let t = match sort {
            Bank::BOOL => self.terms.truth(rng.chance(1, 2)),
            Bank::INT => self.terms.int(rng.between(-3, 3)).unwrap(),
            s if s == self.data => self.terms.con(self.none, &[]).unwrap(),
            s => self.terms.empty(s).unwrap(),
        };
        (t, t)
    }

    fn truth(&mut self, rng: &mut Rng, d: u32) -> Pair {
        match rng.below(8) {
            0 => {
                let a = self.make(rng, Bank::BOOL, d);
                (self.plain(Op::Not, &[a.0]), self.terms.not(a.1).unwrap())
            }
            1 | 2 => {
                let n = rng.between(0, 3);
                let (plain, smart): (Vec<_>, Vec<_>) = (0..n).map(|_| self.make(rng, Bank::BOOL, d)).unzip();
                if rng.chance(1, 2) {
                    (self.plain(Op::And, &plain), self.terms.and(&smart).unwrap())
                } else {
                    (self.plain(Op::Or, &plain), self.terms.or(&smart).unwrap())
                }
            }
            3 | 4 => {
                let (a, b) = (self.make(rng, Bank::INT, d), self.make(rng, Bank::INT, d));
                (self.plain(Op::Le, &[a.0, b.0]), self.terms.le(a.1, b.1).unwrap())
            }
            5 => {
                let sorts = [Bank::BOOL, Bank::INT, self.map, self.seq, self.data];
                let sort = *rng.pick(&sorts).unwrap();
                let (a, b) = (self.make(rng, sort, d), self.make(rng, sort, d));
                let (lo, hi) = (a.0.min(b.0), a.0.max(b.0));
                (self.plain(Op::Eq, &[lo, hi]), self.terms.eq(a.1, b.1).unwrap())
            }
            6 => {
                let of = if rng.chance(1, 2) { self.map } else { self.seq };
                let (m, k) = (self.make(rng, of, d), self.make(rng, Bank::INT, d));
                (self.plain(Op::Has, &[m.0, k.0]), self.terms.has(m.1, k.1).unwrap())
            }
            _ => {
                let a = self.make(rng, self.data, d);
                (self.plain(Op::Is(self.some), &[a.0]), self.terms.is(self.some, a.1).unwrap())
            }
        }
    }

    fn number(&mut self, rng: &mut Rng, d: u32) -> Pair {
        match rng.below(6) {
            0 | 1 => {
                let (a, b) = (self.make(rng, Bank::INT, d), self.make(rng, Bank::INT, d));
                (self.plain(Op::Add, &[a.0, b.0]), self.terms.add(a.1, b.1).unwrap())
            }
            2 => {
                let by = *rng.pick(&[-3, -2, -1, 2, 3]).unwrap();
                let a = self.make(rng, Bank::INT, d);
                (self.plain(Op::Scale(by), &[a.0]), self.terms.scale(by, a.1).unwrap())
            }
            3 => {
                let m = *rng.pick(&[-4, -3, 2, 3, 4]).unwrap();
                let a = self.make(rng, Bank::INT, d);
                (self.plain(Op::Mod(m), &[a.0]), self.terms.modulo(a.1, m).unwrap())
            }
            4 => {
                let a = self.make(rng, self.data, d);
                // A field of another constructor is any value: only where it is there are the two compared.
                let (is, zero) = (self.plain(Op::Is(self.some), &[a.0]), self.terms.int(0).unwrap());
                let part = self.plain(Op::Sel(self.some, 0), &[a.0]);
                let smart = self.terms.sel(self.some, 0, a.1).unwrap();
                (self.plain(Op::Ite, &[is, part, zero]), self.terms.ite(is, smart, zero).unwrap())
            }
            _ => {
                // The number of members, of those above a number, or their sum.
                let of = if rng.chance(1, 2) { self.map } else { self.seq };
                let over = self.make(rng, of, d);
                let item = self.plain(Op::Bound(0, Bank::INT), &[]);
                let (one, zero, end) = (
                    self.terms.int(1).unwrap(),
                    self.terms.int(0).unwrap(),
                    self.terms.int(rng.between(-2, 2)).unwrap(),
                );
                let above = self.plain(Op::Le, &[end, item]);
                let weight = match rng.below(3) {
                    0 => one,
                    1 => item,
                    _ => self.plain(Op::Ite, &[above, one, zero]),
                };
                (self.plain(Op::Agg, &[over.0, weight]), self.terms.agg(over.1, weight).unwrap())
            }
        }
    }
}

#[test]
fn a_constructor_is_worth_what_the_operator_is() {
    let mut rng = Rng::new(7);
    let mut told_apart = 0;
    for round in 0..4_000u64 {
        let mut w = world();
        let sort = *rng.pick(&[Bank::BOOL, Bank::BOOL, Bank::INT, w.map, w.seq]).unwrap();
        let (plain, smart) = w.make(&mut rng, sort, 4);
        told_apart += u32::from(plain != smart);
        for seed in 0..6 {
            let mut model = Model { seed: round * 100 + seed, ..Model::default() };
            for (&sort, vars) in &w.vars {
                let values = domain(&w.terms.bank, sort);
                for &v in vars {
                    let n = w.terms.var_of(v).unwrap();
                    model.vars.insert((n, sort), rng.pick(&values).unwrap().clone());
                }
            }
            let (a, b) = (model.value(&w.terms.bank, plain), model.value(&w.terms.bank, smart));
            assert_eq!(a, b, "round {round}: {} became {}", w.terms.show(plain), w.terms.show(smart));
        }
    }
    assert!(told_apart > 2_000, "only {told_apart} terms were changed: the test looks at nothing");
}
