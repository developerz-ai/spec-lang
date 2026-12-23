//! Random terms, facts and rules, small enough for the reference model.

use super::Terms;
use super::model::{Model, Val, Var, domain, free};
use super::proof::subterms;
use spec_lang_proof::{Bank, Branch, ConId, FactId, Op, Rule, Sort, SortId, TermId};
use std::collections::BTreeSet;

/// SplitMix64: a seed gives the same run on every machine.
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    pub fn pick<T: Clone>(&mut self, all: &[T]) -> T {
        all[self.below(all.len())].clone()
    }

    pub fn between(&mut self, least: i128, most: i128) -> i128 {
        least + self.below((most - least + 1) as usize) as i128
    }
}

/// A bank with a few sorts, and random terms over them.
pub struct Gen {
    pub rng: Rng,
    pub bank: Bank,
    pub e: SortId,
    data: SortId,
    /// Two of them take the same field, so that one may be taken for the other.
    cons: Vec<ConId>,
    /// The sort of the map's keys: that of its values for some seeds.
    key: SortId,
    map: SortId,
    seq: SortId,
    /// Write the variable 1 of sort `e` for 0.
    renamed: bool,
}

impl Terms for Gen {
    fn bank(&mut self) -> &mut Bank {
        &mut self.bank
    }
}

/// Variables of each sort in the terms: numbers from 0. Made-up ones come after.
const VARS: usize = 2;

impl Gen {
    pub fn new(seed: u64) -> Gen {
        let mut bank = Bank::new();
        let e = bank.sort(Sort::Opaque(0)).unwrap();
        let data = bank.declare().unwrap();
        let cons = bank.define(data, &[&[], &[e], &[Bank::BOOL, e], &[e]]).unwrap();
        let key = if seed.is_multiple_of(4) { Bank::INT } else { e };
        let map = bank.sort(Sort::Map(key, Bank::INT)).unwrap();
        let seq = bank.sort(Sort::Seq(e)).unwrap();
        Gen { rng: Rng(seed), bank, e, data, cons, key, map, seq, renamed: false }
    }

    /// Two closed `Bool` terms that differ in this: where one has the variable 0 of sort `e`, the other has 1.
    pub fn twins(&mut self, depth: u32) -> (TermId, TermId) {
        let start = self.rng.0;
        let first = self.formula(depth);
        self.rng.0 = start;
        self.renamed = true;
        let second = self.formula(depth);
        self.renamed = false;
        (first, second)
    }

    /// Hypotheses and a goal that often follows from them.
    pub fn claim(&mut self) -> (Vec<TermId>, TermId) {
        let (a, b, c) = (self.formula(2), self.formula(2), self.formula(2));
        match self.rng.below(4) {
            // By cases.
            0 => {
                let (either, first, second) = (self.or(&[a, b]), self.implies(a, c), self.implies(b, c));
                (vec![either, first, second], c)
            }
            // By a chain of orders, whose middle is a sum half of the time.
            1 => {
                let mut int = || self.term(Bank::INT, 2, &mut Vec::new());
                let (x, y, z, more) = (int(), int(), int(), int());
                let (left, right) = (self.add(x, more), self.add(z, more));
                let hyps = vec![self.less(x, y), self.le(y, z), a];
                (hyps, self.less(left, right))
            }
            // From `x = y`, what is said of `x` holds of `y`.
            2 => {
                let (of_x, of_y) = self.twins(3);
                let (x, y) = (self.var(0, self.e), self.var(1, self.e));
                let (equal, either) = (self.eq(x, y), self.or(&[of_x, a]));
                (vec![equal, either], self.or(&[a, of_y]))
            }
            _ => (vec![a, b], c),
        }
    }

    /// A closed `Bool` term.
    pub fn formula(&mut self, depth: u32) -> TermId {
        self.term(Bank::BOOL, depth, &mut Vec::new())
    }

    /// A closed term of any of the sorts.
    pub fn any(&mut self, depth: u32) -> TermId {
        let sort = self.rng.pick(&[Bank::BOOL, Bank::INT, self.e, self.data, self.map, self.seq]);
        self.term(sort, depth, &mut Vec::new())
    }

    /// A term of the sort under the binders `bound`, outermost first.
    fn term(&mut self, sort: SortId, depth: u32, bound: &mut Vec<SortId>) -> TermId {
        if depth == 0 || self.rng.below(5) == 0 {
            return self.leaf(sort, bound);
        }
        let less = depth - 1;
        if self.rng.below(8) == 0 {
            let c = self.term(Bank::BOOL, less, bound);
            let (a, b) = (self.term(sort, less, bound), self.term(sort, less, bound));
            return self.ite(c, a, b);
        }
        if sort == Bank::BOOL {
            return self.truth(less, bound);
        }
        if sort == Bank::INT {
            return match self.rng.below(6) {
                0 => {
                    let (a, b) = (self.term(sort, less, bound), self.term(sort, less, bound));
                    self.add(a, b)
                }
                1 => {
                    let (a, by) = (self.term(sort, less, bound), self.rng.between(-2, 2));
                    self.t(Op::Scale(by), &[a])
                }
                2 => {
                    let (a, by) = (self.term(sort, less, bound), self.rng.pick(&[-3, -2, 2, 3]));
                    self.t(Op::Mod(by), &[a])
                }
                3 => {
                    let (m, k) = (self.term(self.map, less, bound), self.term(self.key, less, bound));
                    self.get(m, k)
                }
                _ => self.weighed(less, bound),
            };
        }
        if sort == self.e {
            let of = self.term(self.data, less, bound);
            let (con, n) = self.rng.pick(&[(self.cons[1], 0), (self.cons[2], 1), (self.cons[3], 0)]);
            return if self.rng.below(2) == 0 { self.sel(con, n, of) } else { self.t(Op::App(0, sort), &[of]) };
        }
        if sort == self.data {
            let (x, p) = (self.term(self.e, less, bound), self.term(Bank::BOOL, less, bound));
            return match self.rng.below(4) {
                0 => self.con(self.cons[1], &[x]),
                1 => self.con(self.cons[2], &[p, x]),
                2 => self.con(self.cons[3], &[x]),
                _ => self.t(Op::App(1, sort), &[x]),
            };
        }
        if sort == self.map {
            let (m, k) = (self.term(sort, less, bound), self.term(self.key, less, bound));
            let v = self.term(Bank::INT, less, bound);
            return if self.rng.below(3) == 0 { self.remove(m, k) } else { self.store(m, k, v) };
        }
        let s = self.term(sort, less, bound);
        if self.rng.below(3) == 0 {
            let other = self.term(sort, less, bound);
            self.t(Op::Concat, &[s, other])
        } else {
            let x = self.term(self.e, less, bound);
            self.t(Op::Push, &[s, x])
        }
    }

    fn weighed(&mut self, depth: u32, bound: &mut Vec<SortId>) -> TermId {
        let (over, binds) =
            if self.rng.below(2) == 0 { (self.map, vec![self.key, Bank::INT]) } else { (self.seq, vec![self.e]) };
        let over = self.term(over, depth, bound);
        let length = bound.len();
        bound.extend(binds);
        let weight = self.term(Bank::INT, depth.min(1), bound);
        bound.truncate(length);
        self.agg(over, weight)
    }

    fn truth(&mut self, less: u32, bound: &mut Vec<SortId>) -> TermId {
        let sort = self.rng.pick(&[Bank::BOOL, Bank::INT, self.e, self.data, self.map]);
        match self.rng.below(11) {
            0 => {
                let a = self.term(Bank::BOOL, less, bound);
                self.not(a)
            }
            n @ (1 | 2) => {
                let all: Vec<TermId> = (0..self.rng.below(4)).map(|_| self.term(Bank::BOOL, less, bound)).collect();
                if n == 1 { self.and(&all) } else { self.or(&all) }
            }
            3 | 4 => {
                let (a, b) = (self.term(sort, less, bound), self.term(sort, less, bound));
                self.eq(a, b)
            }
            5 | 6 => {
                let (a, b) = (self.term(Bank::INT, less, bound), self.term(Bank::INT, less, bound));
                self.le(a, b)
            }
            7 => {
                let of = self.term(self.data, less, bound);
                let con = self.rng.pick(&self.cons.clone());
                self.t(Op::Is(con), &[of])
            }
            8 => {
                let (over, of) = self.rng.pick(&[(self.map, self.key), (self.seq, self.e)]);
                let (over, x) = (self.term(over, less, bound), self.term(of, less, bound));
                self.has(over, x)
            }
            n => {
                let sort = self.rng.pick(&[Bank::BOOL, self.e, self.data]);
                bound.push(sort);
                let body = self.term(Bank::BOOL, less, bound);
                bound.pop();
                if n == 9 { self.forall(sort, body) } else { self.exists(sort, body) }
            }
        }
    }

    fn leaf(&mut self, sort: SortId, bound: &[SortId]) -> TermId {
        let near: Vec<u32> = (0..bound.len() as u32).filter(|&n| bound[bound.len() - 1 - n as usize] == sort).collect();
        if !near.is_empty() && self.rng.below(3) > 0 {
            let n = self.rng.pick(&near);
            return self.bound(n, sort);
        }
        if self.rng.below(3) == 0 {
            let n = self.rng.below(2);
            match n {
                _ if sort == Bank::BOOL => return self.rng.pick(&[Bank::TRUE, Bank::FALSE]),
                _ if sort == Bank::INT => {
                    let n = self.rng.between(-1, 2);
                    return self.int(n);
                }
                n if sort == self.e => return self.t(Op::Lit(n as u32, sort), &[]),
                _ if sort == self.data => return self.con(self.cons[0], &[]),
                _ => return self.empty(sort),
            }
        }
        let n = self.rng.below(VARS) as u32;
        self.var(if self.renamed && sort == self.e { 1 } else { n }, sort)
    }

    /// Values for the variables of these terms.
    pub fn model(&mut self, bank: &Bank, terms: &[TermId]) -> Model {
        let vars: BTreeSet<Var> = free(bank, terms);
        let pick = |&(n, sort): &Var| -> (Var, Val) { ((n, sort), self.rng.pick(&domain(bank, sort))) };
        let vars = vars.iter().map(pick).collect();
        Model { vars, seed: self.rng.next() }
    }

    /// A rule with arguments that often fit it, taken from the facts of the
    /// branch, and sometimes ones that must be refused.
    pub fn rule(&mut self, branch: &mut Branch) -> Rule {
        std::mem::swap(&mut self.bank, &mut branch.bank);
        let facts = branch.facts().to_vec();
        let near: Vec<TermId> = subterms(&self.bank, &facts).into_iter().collect();
        let of = |gen_: &Gen, want: &dyn Fn(&Bank, TermId) -> bool| -> Vec<TermId> {
            near.iter().copied().filter(|&t| want(&gen_.bank, t)).collect()
        };
        let op = |bank: &Bank, t: TermId| bank.term(t).unwrap().op.clone();
        let sort = |bank: &Bank, t: TermId| bank.sort_of(t).unwrap();
        // Mostly the first number free, else one that may be taken.
        let next = facts.iter().map(|&f| self.bank.vars(f).unwrap()).max().unwrap_or(0) as u32;
        let next = next.max(VARS as u32);
        let fresh = if self.rng.below(4) == 0 { self.rng.below(next as usize) as u32 } else { next };
        let fact = |gen_: &mut Gen, want: &dyn Fn(&Op) -> bool| {
            let fits: Vec<usize> = (0..facts.len()).filter(|&n| want(&op(&gen_.bank, facts[n]))).collect();
            let n = if fits.is_empty() { gen_.rng.below(facts.len()) } else { gen_.rng.pick(&fits) };
            FactId(n as u32)
        };
        let either = |gen_: &mut Gen, fits: Vec<TermId>, or: SortId| {
            if fits.is_empty() || gen_.rng.below(4) == 0 {
                gen_.term(or, 2, &mut Vec::new())
            } else {
                gen_.rng.pick(&fits)
            }
        };
        let (e, key, data, map, seq) = (self.e, self.key, self.data, self.map, self.seq);
        let rule = match self.rng.below(14) {
            0 => {
                let and = fact(self, &|op| *op == Op::And);
                Rule::Conjunct { and, at: self.rng.below(3) as u32 }
            }
            1 => Rule::Negate { not: fact(self, &|op| *op == Op::Not) },
            2 | 3 => {
                let uses = (0..facts.len() as u32).filter(|_| self.rng.below(4) > 0).map(FactId).collect();
                let truths = of(self, &|bank, t| sort(bank, t) == Bank::BOOL);
                let mut gives = either(self, truths, Bank::BOOL);
                match self.rng.below(3) {
                    0 => gives = self.not(gives),
                    1 => {
                        let a = self.rng.pick(&near);
                        let same = of(self, &|bank, t| sort(bank, t) == sort(bank, a));
                        let b = self.rng.pick(&same);
                        gives = self.eq(a, b);
                    }
                    _ => {}
                }
                Rule::Congruence { uses, gives }
            }
            4 => self.linear(&facts),
            5 | 6 => {
                let forall = fact(self, &|op| matches!(op, Op::Forall(_)));
                let want = match op(&self.bank, facts[forall.0 as usize]) {
                    Op::Forall(s) if self.rng.below(8) > 0 => s,
                    _ => e,
                };
                let fits = of(self, &|bank, t| sort(bank, t) == want);
                Rule::Instance { forall, at: either(self, fits, want) }
            }
            7 => Rule::Witness { exists: fact(self, &|op| matches!(op, Op::Exists(_))), fresh },
            8 => {
                let fits = of(self, &|bank, t| sort(bank, t) == data);
                Rule::Exhaust { of: either(self, fits, data) }
            }
            9 => Rule::Shape { is: fact(self, &|op| matches!(op, Op::Is(_))) },
            10 => {
                let fits = of(self, &|bank, t| matches!(op(bank, t), Op::Mod(_)));
                Rule::Modulo { of: either(self, fits, Bank::INT), fresh }
            }
            11 => {
                let fits = of(self, &|bank, t| matches!(op(bank, t), Op::Has | Op::Get | Op::Agg));
                Rule::Read { of: either(self, fits, Bank::INT) }
            }
            12 => {
                let fits = of(self, &|bank, t| sort(bank, t) == map);
                let (left, right) = (either(self, fits.clone(), map), either(self, fits, map));
                Rule::Differ { left, right, fresh }
            }
            _ => {
                let fits = of(self, &|bank, t| op(bank, t) == Op::Agg);
                let left = if self.rng.below(2) == 0 {
                    self.weighed(1, &mut Vec::new())
                } else {
                    either(self, fits, Bank::INT)
                };
                let over = self.bank.term(left).unwrap().args.first().copied().unwrap_or(left);
                match self.rng.below(3) {
                    0 => {
                        let of = if sort(&self.bank, over) == map { key } else { e };
                        let member = self.term(of, 1, &mut Vec::new());
                        Rule::SumMember { sum: left, member, fresh }
                    }
                    1 if sort(&self.bank, over) == seq => {
                        let weight = self.term(Bank::INT, 1, &mut vec![e]);
                        Rule::SumLe { left, right: self.agg(over, weight), fresh }
                    }
                    _ => Rule::SumLe { left, right: self.weighed(1, &mut Vec::new()), fresh },
                }
            }
        };
        std::mem::swap(&mut self.bank, &mut branch.bank);
        rule
    }

    /// A sum of one or two facts, and a conclusion near what it gives.
    fn linear(&mut self, facts: &[TermId]) -> Rule {
        let relation = |bank: &Bank, t: TermId| match bank.term(t).unwrap().op {
            Op::Le => true,
            Op::Eq => bank.sort_of(bank.term(t).unwrap().args[0]).unwrap() == Bank::INT,
            _ => false,
        };
        let fits: Vec<usize> = (0..facts.len()).filter(|&n| relation(&self.bank, facts[n])).collect();
        let (mut uses, mut left, mut right) = (Vec::new(), Vec::new(), Vec::new());
        let mut exact = true;
        for _ in 0..=self.rng.below(2) {
            let n = if fits.is_empty() { self.rng.below(facts.len()) } else { self.rng.pick(&fits) };
            let (by, term) = (self.rng.between(-1, 3), self.bank.term(facts[n]).unwrap().clone());
            uses.push((FactId(n as u32), by));
            exact &= term.op == Op::Eq;
            if relation(&self.bank, facts[n]) {
                left.push(self.t(Op::Scale(by), &[term.args[0]]));
                right.push(self.t(Op::Scale(by), &[term.args[1]]));
            }
        }
        let slack = self.rng.between(-1, 1);
        right.push(self.int(slack));
        let (a, b) = (self.t(Op::Add, &left), self.t(Op::Add, &right));
        let gives = if exact && self.rng.below(2) == 0 { self.eq(a, b) } else { self.le(a, b) };
        Rule::Linear { uses, by: self.rng.between(0, 2), gives }
    }
}
