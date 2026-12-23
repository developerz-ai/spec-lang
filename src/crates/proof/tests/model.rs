//! Every rule, on every small instance, against the reference model.
//!
//! A step is sound when each interpretation that makes the branch's facts
//! true makes the added fact true too, for some value of the variable the
//! rule makes up. [`sound`] asks exactly that of the fact the kernel itself
//! adds, over every assignment of small values.
#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::model::{Model, Val, Var, extend, free, models};
use common::{PLENTY, Terms};
use spec_lang_proof::{Bank, Branch, Closing, ConId, FactId, Fault, Op, Problem, Rule, Sort, SortId, TermId};
use std::collections::BTreeSet;

/// The sorts the tests use, and shorthands to write terms.
struct Kit {
    bank: Bank,
    /// An opaque sort: three members in the model, the literals 0 to 2.
    e: SortId,
    /// `None | Some(Int) | Both(e, Bool)`.
    data: SortId,
    cons: Vec<ConId>,
    /// From `e` to `Int`, from `e` to `Bool`, and sequences of `Int`.
    counts: SortId,
    flags: SortId,
    ints: SortId,
}

impl Kit {
    fn new() -> Kit {
        let mut bank = Bank::new();
        let e = bank.sort(Sort::Opaque(0)).unwrap();
        let data = bank.declare().unwrap();
        let cons = bank.define(data, &[&[], &[Bank::INT], &[e, Bank::BOOL]]).unwrap();
        let counts = bank.sort(Sort::Map(e, Bank::INT)).unwrap();
        let flags = bank.sort(Sort::Map(e, Bank::BOOL)).unwrap();
        let ints = bank.sort(Sort::Seq(Bank::INT)).unwrap();
        Kit { bank, e, data, cons, counts, flags, ints }
    }

    /// Weights for a sum whose innermost variable is an `Int`, and the next one out, if any, a key.
    fn weights(&mut self, key: Option<SortId>) -> Vec<TermId> {
        let value = self.bound(0, Bank::INT);
        let (zero, one, less) = (self.int(0), self.int(1), self.int(-1));
        let twice = self.t(Op::Scale(-2), &[value]);
        let positive = self.le(one, value);
        let count = self.one_if(positive);
        let mut all = vec![zero, one, less, value, twice, count];
        if let Some(sort) = key {
            let (key, chosen) = (self.bound(1, sort), self.t(Op::Lit(1, sort), &[]));
            let mine = self.eq(key, chosen);
            all.push(self.ite(mine, value, zero));
        }
        all
    }
}

impl Terms for Kit {
    fn bank(&mut self) -> &mut Bank {
        &mut self.bank
    }
}

const FRESH: u32 = 100;

/// Applies `rule` to a branch with these facts, and checks the fact it adds
/// in every model. Gives that fact, and in how many models the facts held.
fn sound(bank: &Bank, facts: &[TermId], rule: &Rule, fresh: Option<SortId>) -> (TermId, usize) {
    let problem = Problem { bank: bank.clone(), hyps: facts.to_vec(), goal: Bank::FALSE };
    let mut branch = Branch::new(&problem, PLENTY).unwrap();
    let id = branch.apply(rule).unwrap_or_else(|fault| panic!("{rule:?}: {fault}"));
    let gives = branch.facts()[id.0 as usize];
    let bank = &branch.bank;
    let made_up: Vec<Var> = fresh.map(|sort| (FRESH, sort)).into_iter().collect();
    let mut vars = free(bank, facts);
    vars.extend(free(bank, &[gives]));
    vars.retain(|var| !made_up.contains(var));
    let mut held = 0;
    for model in models(bank, &vars, 2) {
        if facts.iter().all(|&f| model.holds(bank, f)) {
            held += 1;
            assert!(extend(bank, &model, gives, &made_up).is_some(), "{rule:?} is false in {model:?}");
        }
    }
    assert!(held > 0, "no model of the facts: {rule:?} was not tried");
    (gives, held)
}

fn satisfiable(bank: &Bank, t: TermId) -> bool {
    models(bank, &free(bank, &[t]), 2).iter().any(|m| m.holds(bank, t))
}

/// Whether the closed `Bool` terms agree in every model.
fn equivalent(bank: &Bank, a: TermId, b: TermId) -> bool {
    models(bank, &free(bank, &[a, b]), 2).iter().all(|m| m.holds(bank, a) == m.holds(bank, b))
}

const F0: FactId = FactId(0);
const F1: FactId = FactId(1);

// ---- logic

#[test]
fn a_conjunct_of_a_true_and_is_true() {
    let mut k = Kit::new();
    let parts: Vec<TermId> = (0..3).map(|n| k.var(n, Bank::BOOL)).collect();
    let and = k.and(&parts);
    for at in 0..3 {
        assert_eq!(sound(&k.bank, &[and], &Rule::Conjunct { and: F0, at }, None).0, parts[at as usize]);
    }
}

#[test]
fn a_moved_not_says_the_same() {
    let mut k = Kit::new();
    let (p, q) = (k.var(0, Bank::BOOL), k.var(1, Bank::BOOL));
    let (a, b) = (k.var(2, Bank::INT), k.var(3, Bank::INT));
    let mut under = vec![k.not(p), k.and(&[p, q]), k.and(&[]), k.or(&[p, q]), k.or(&[]), k.le(a, b), k.eq(a, b)];
    for sort in [Bank::BOOL, Bank::INT, k.e, k.data] {
        let (x, y) = (k.bound(0, sort), k.var(4, sort));
        let same = k.eq(x, y);
        let some = k.t(Op::App(0, Bank::BOOL), &[x]);
        for body in [same, some, p] {
            under.push(k.forall(sort, body));
            under.push(k.exists(sort, body));
        }
    }
    for a in under {
        let not = k.not(a);
        // `Not(And())` and `Not(true)` have no model, so ask for the same truth both ways.
        let problem = Problem { bank: k.bank.clone(), hyps: vec![not], goal: Bank::FALSE };
        let mut branch = Branch::new(&problem, PLENTY).unwrap();
        let id = branch.apply(&Rule::Negate { not: F0 }).unwrap();
        assert!(equivalent(&branch.bank, not, branch.facts()[id.0 as usize]), "{:?}", k.bank.term(a));
    }
    // Two values that differ and are no integers have no order to be in.
    let (x, y) = (k.var(5, k.e), k.var(6, k.e));
    let same = k.eq(x, y);
    let not = k.not(same);
    let problem = Problem { bank: k.bank, hyps: vec![not], goal: Bank::FALSE };
    let refused = Branch::new(&problem, PLENTY).unwrap().apply(&Rule::Negate { not: F0 });
    assert!(matches!(refused, Err(Fault::Needs(_))));
}

/// Quantified bodies about `Bound(0)` of a sort, some with a second binder inside.
fn bodies(k: &mut Kit, sort: SortId) -> Vec<TermId> {
    let (x, y) = (k.bound(0, sort), k.var(0, sort));
    let same = k.eq(x, y);
    let some = k.t(Op::App(0, Bank::BOOL), &[x]);
    // `x` seen from under one more binder, beside that binder's own variable.
    let (outer, inner) = (k.bound(1, sort), k.bound(0, sort));
    let pair = k.eq(outer, inner);
    let other = k.t(Op::App(1, Bank::BOOL), &[inner]);
    let both = k.or(&[pair, other]);
    let nested = [k.forall(sort, both), k.exists(sort, pair)];
    let mixed = k.t(Op::Or, &[some, nested[0]]);
    vec![same, some, nested[0], nested[1], mixed]
}

#[test]
fn an_instance_of_a_true_forall_is_true() {
    let mut k = Kit::new();
    let mut held = 0;
    for sort in [Bank::BOOL, Bank::INT, k.e, k.data] {
        let at = [k.var(0, sort), k.var(1, sort)];
        for body in bodies(&mut k, sort) {
            let not = k.not(body);
            let either = k.or(&[body, not]);
            for body in [body, not, either] {
                let forall = k.forall(sort, body);
                for at in at.into_iter().filter(|_| satisfiable(&k.bank, forall)) {
                    held += sound(&k.bank, &[forall], &Rule::Instance { forall: F0, at }, None).1;
                }
            }
        }
    }
    assert!(held > 500, "{held}");
}

#[test]
fn a_true_exists_has_a_witness() {
    let mut k = Kit::new();
    let mut held = 0;
    for sort in [Bank::BOOL, Bank::INT, k.e, k.data] {
        for body in bodies(&mut k, sort) {
            let exists = k.exists(sort, body);
            if satisfiable(&k.bank, exists) {
                held += sound(&k.bank, &[exists], &Rule::Witness { exists: F0, fresh: FRESH }, Some(sort)).1;
            }
        }
    }
    assert!(held > 50, "{held}");
}

// ---- data

#[test]
fn a_value_has_one_of_its_constructors_and_is_built_from_its_fields() {
    let mut k = Kit::new();
    // Of the second sort's constructors only the name tells them apart.
    for (sort, cons) in [(k.data, k.cons.clone()), k.data(&[&[Bank::INT], &[Bank::INT]])] {
        let x = k.var(0, sort);
        sound(&k.bank, &[], &Rule::Exhaust { of: x }, None);
        for con in cons {
            let is = k.t(Op::Is(con), &[x]);
            sound(&k.bank, &[is], &Rule::Shape { is: F0 }, None);
        }
    }
}

// ---- equality

/// Terms over few variables that touch every arm of the closure.
fn formulas(k: &mut Kit) -> Vec<TermId> {
    let (p, q) = (k.var(0, Bank::BOOL), k.var(1, Bank::BOOL));
    let (x, y) = (k.var(2, k.e), k.var(3, k.e));
    let (d, n) = (k.var(4, k.data), k.var(5, Bank::INT));
    let (a, b) = (k.t(Op::Lit(0, k.e), &[]), k.t(Op::Lit(1, k.e), &[]));
    let [none, some, both] = k.cons[..] else { unreachable!() };
    let (zero, one) = (k.int(0), k.int(1));
    let built = [k.con(none, &[]), k.con(some, &[n]), k.con(some, &[one])];
    let pairs = [k.con(both, &[x, p]), k.con(both, &[y, q])];
    let picked = k.ite(p, x, y);
    let (fx, fy) = (k.t(Op::App(0, k.e), &[x]), k.t(Op::App(0, k.e), &[y]));
    let ffx = k.t(Op::App(0, k.e), &[fx]);
    let key = k.bound(1, k.e);
    let mine = k.eq(key, x);
    let weight = k.one_if(mine);
    let (m, l) = (k.empty(k.counts), k.t(Op::App(1, k.counts), &[x]));
    let sums = [k.agg(m, weight), k.agg(l, weight)];
    let mut all = vec![p, q, Bank::TRUE, Bank::FALSE];
    let mut equal = |k: &mut Kit, a, b| {
        let eq = k.eq(a, b);
        all.push(eq);
        eq
    };
    let pq = equal(k, p, q);
    let xy = equal(k, x, y);
    for (l, r) in [(x, a), (y, b), (fx, fy), (fx, x), (ffx, x), (picked, y), (n, zero), (n, one)] {
        equal(k, l, r);
    }
    for (l, r) in
        [(d, built[0]), (d, built[1]), (d, built[2]), (d, pairs[0]), (pairs[0], pairs[1]), (m, l), (sums[0], sums[1])]
    {
        equal(k, l, r);
    }
    for con in [none, some, both] {
        all.push(k.t(Op::Is(con), &[d]));
    }
    let (value, first) = (k.sel(some, 0, d), k.sel(both, 0, d));
    all.push(k.eq(value, one));
    all.push(k.eq(first, x));
    all.extend([k.and(&[p, xy]), k.or(&[q, xy]), k.or(&[p, q]), k.ite(pq, q, xy)]);
    all.extend([k.and(&[]), k.or(&[]), k.and(&[p, p, q])]);
    all.push(k.le(value, one));
    let nots: Vec<TermId> = all.iter().map(|&t| k.not(t)).collect();
    all.extend(nots);
    all.sort_unstable();
    all.dedup();
    all
}

#[test]
fn equality_reasoning_gives_nothing_that_is_false_somewhere() {
    let mut k = Kit::new();
    let all = formulas(&mut k);
    let models = models(&k.bank, &free(&k.bank, &all), 2);
    // One bit per model, for each formula.
    let truth: Vec<Vec<u64>> = all
        .iter()
        .map(|&t| {
            let bits = models.iter().map(|m| m.holds(&k.bank, t));
            let bits: Vec<bool> = bits.collect();
            bits.chunks(64).map(|c| c.iter().enumerate().fold(0, |w, (n, &b)| w | u64::from(b) << n)).collect()
        })
        .collect();
    let (mut closed, mut given, mut missed) = (0, 0, 0);
    for (i, &a) in all.iter().enumerate() {
        for (j, &b) in all.iter().enumerate().skip(i) {
            let both: Vec<u64> = truth[i].iter().zip(&truth[j]).map(|(a, b)| a & b).collect();
            let problem = Problem { bank: k.bank.clone(), hyps: vec![a, b], goal: Bank::FALSE };
            let mut branch = Branch::new(&problem, PLENTY).unwrap();
            if branch.close(&Closing::Congruence(vec![F0, F1])).is_ok() {
                assert!(both.iter().all(|&w| w == 0), "closed on {a:?} and {b:?}, which have a model");
                closed += 1;
                continue;
            }
            missed += usize::from(both.iter().all(|&w| w == 0));
            let start = branch.mark();
            for (n, &gives) in all.iter().enumerate() {
                let follows = both.iter().zip(&truth[n]).all(|(w, t)| w & !t == 0);
                // What follows may be given: a few of them say how often it is.
                if follows && (i + j + n) % 8 > 0 {
                    continue;
                }
                if branch.apply(&Rule::Congruence { uses: vec![F0, F1], gives }).is_ok() {
                    assert!(follows, "{gives:?} from {a:?} and {b:?} has a counter-model");
                    branch.back_to(start);
                    given += 1;
                }
            }
        }
    }
    // The closure must also be of use: most contradictions here need no case split.
    assert!(closed > 4 * missed && given > 1_000, "closed {closed}, missed {missed}, gave {given}");
}

#[test]
fn a_field_is_read_from_its_own_constructor_only() {
    let mut k = Kit::new();
    let (_, sides) = k.data(&[&[Bank::INT], &[Bank::INT]]);
    let n = k.var(0, Bank::INT);
    let left = k.con(sides[0], &[n]);
    for (con, follows) in [(sides[0], true), (sides[1], false)] {
        let field = k.sel(con, 0, left);
        let gives = k.eq(field, n);
        let problem = Problem { bank: k.bank.clone(), hyps: vec![], goal: Bank::FALSE };
        let given = Branch::new(&problem, PLENTY).unwrap().apply(&Rule::Congruence { uses: vec![], gives });
        assert_eq!(given.is_ok(), follows);
        let everywhere = models(&k.bank, &free(&k.bank, &[gives]), 8).iter().all(|m| m.holds(&k.bank, gives));
        assert_eq!(everywhere, follows);
    }
}

// ---- integers

/// `x`, `y`, and `Le` and `Eq` facts over them with small coefficients.
fn relations(k: &mut Kit) -> Vec<TermId> {
    let (x, y) = (k.var(0, Bank::INT), k.var(1, Bank::INT));
    let mut all = Vec::new();
    for (a, b, c) in
        [(1, 0, 0), (-1, 0, 1), (0, 1, 1), (1, -1, 0), (-1, 1, 1), (2, -2, 1), (3, 0, -1), (-2, 4, 3), (0, 0, 1)]
    {
        let parts = [k.t(Op::Scale(a), &[x]), k.t(Op::Scale(b), &[y]), k.int(c)];
        let left = k.t(Op::Add, &parts);
        let zero = k.int(0);
        all.push(k.le(left, zero));
        all.push(k.eq(zero, left));
    }
    all
}

#[test]
fn a_sum_of_facts_gives_only_what_follows() {
    let mut k = Kit::new();
    let all = relations(&mut k);
    let vars = free(&k.bank, &all);
    let points: Vec<Model> = (-8..=8)
        .flat_map(|x| (-8..=8).map(move |y| (x, y)))
        .map(|(x, y)| {
            let values = [Val::Int(x), Val::Int(y)];
            Model { vars: vars.iter().copied().zip(values).collect(), seed: 0 }
        })
        .collect();
    let truth: Vec<Vec<bool>> = all.iter().map(|&t| points.iter().map(|m| m.holds(&k.bank, t)).collect()).collect();
    let problem = Problem { bank: k.bank.clone(), hyps: all.clone(), goal: Bank::FALSE };
    let mut branch = Branch::new(&problem, PLENTY).unwrap();
    let start = branch.mark();
    let (mut closed, mut given) = (0, 0);
    for i in 0..all.len() {
        for j in 0..=i {
            for (p, q) in (-2..=3).flat_map(|p| (-2..=3).map(move |q| (p, q))) {
                let uses = vec![(FactId(i as u32), p), (FactId(j as u32), q)];
                let both = |n: usize| truth[i][n] && truth[j][n];
                if branch.close(&Closing::Arith(uses.clone())).is_ok() {
                    assert!((0..points.len()).all(|n| !both(n)), "{uses:?} have a solution");
                    closed += 1;
                }
                for by in 0..=3 {
                    for (g, &gives) in all.iter().enumerate() {
                        if branch.apply(&Rule::Linear { uses: uses.clone(), by, gives }).is_ok() {
                            assert!((0..points.len()).all(|n| !both(n) || truth[g][n]), "{uses:?} / {by} to {gives:?}");
                            branch.back_to(start);
                            given += 1;
                        }
                    }
                }
            }
        }
    }
    assert!(closed > 50 && given > 500, "closed {closed}, gave {given}");
}

#[test]
fn rounding_uses_that_integers_are_whole() {
    let mut k = Kit::new();
    let x = k.var(0, Bank::INT);
    let twice = k.t(Op::Scale(2), &[x]);
    let three = k.int(3);
    let fact = k.le(twice, three);
    for (most, follows) in [(0, false), (1, true), (2, true)] {
        let most = k.int(most);
        let gives = k.le(x, most);
        let problem = Problem { bank: k.bank.clone(), hyps: vec![fact], goal: Bank::FALSE };
        let got = Branch::new(&problem, PLENTY).unwrap().apply(&Rule::Linear { uses: vec![(F0, 1)], by: 2, gives });
        assert_eq!(got.is_ok(), follows);
    }
}

#[test]
fn a_remainder_is_floored() {
    for m in (-5..=5).filter(|&m| m != 0) {
        let mut k = Kit::new();
        let (x, y) = (k.var(0, Bank::INT), k.var(1, Bank::INT));
        let tens = k.t(Op::Scale(5), &[x]);
        let a = k.t(Op::Add, &[tens, y]); // from -12 to 12 in the model
        let of = k.t(Op::Mod(m), &[a]);
        sound(&k.bank, &[], &Rule::Modulo { of, fresh: FRESH }, Some(Bank::INT));
    }
}

// ---- collections

#[test]
fn membership_and_reads_follow_the_operation() {
    let mut k = Kit::new();
    let (m, a, v, x) = (k.var(0, k.counts), k.var(1, k.e), k.var(2, Bank::INT), k.var(3, k.e));
    let (s, r, n, z) = (k.var(4, k.ints), k.var(5, k.ints), k.var(6, Bank::INT), k.var(7, Bank::INT));
    let made = [k.empty(k.counts), k.store(m, a, v), k.remove(m, a)];
    for map in made {
        let of = k.has(map, x);
        sound(&k.bank, &[], &Rule::Read { of }, None);
    }
    for map in &made[1..] {
        let of = k.get(*map, x);
        sound(&k.bank, &[], &Rule::Read { of }, None);
    }
    for seq in [k.empty(k.ints), k.t(Op::Push, &[s, n]), k.t(Op::Concat, &[s, r])] {
        let of = k.has(seq, z);
        sound(&k.bank, &[], &Rule::Read { of }, None);
    }
    // At an absent key nothing is said, and of a collection nothing made there is nothing to say.
    for of in [k.t(Op::Get, &[made[0], x]), k.get(m, x), k.has(m, x), k.has(s, z)] {
        let problem = Problem { bank: k.bank.clone(), hyps: vec![], goal: Bank::FALSE };
        assert!(matches!(Branch::new(&problem, PLENTY).unwrap().apply(&Rule::Read { of }), Err(Fault::Needs(_))));
    }
}

#[test]
fn a_sum_follows_the_operation() {
    let mut k = Kit::new();
    let (m, a, v) = (k.var(0, k.counts), k.var(1, k.e), k.var(2, Bank::INT));
    let (s, r, n) = (k.var(4, k.ints), k.var(5, k.ints), k.var(6, Bank::INT));
    let maps = [k.empty(k.counts), k.store(m, a, v), k.remove(m, a)];
    let seqs = [k.empty(k.ints), k.t(Op::Push, &[s, n]), k.t(Op::Concat, &[s, r])];
    for (made, weights) in [(maps, k.weights(Some(k.e))), (seqs, k.weights(None))] {
        for collection in made {
            for &weight in &weights {
                let of = k.agg(collection, weight);
                sound(&k.bank, &[], &Rule::Read { of }, None);
            }
        }
    }
}

#[test]
fn maps_that_differ_differ_at_a_key() {
    let mut k = Kit::new();
    for sort in [k.counts, k.flags] {
        let (left, right) = (k.var(0, sort), k.var(1, sort));
        sound(&k.bank, &[], &Rule::Differ { left, right, fresh: FRESH }, Some(k.e));
    }
}

#[test]
fn a_greater_sum_weighs_more_somewhere() {
    let mut k = Kit::new();
    let (m, l, f) = (k.var(0, k.counts), k.var(1, k.counts), k.var(1, k.flags));
    let s = k.var(2, k.ints);
    let one = k.int(1);
    let weights = k.weights(Some(k.e));
    for &on_left in &weights {
        let left = k.agg(m, on_left);
        for &on_right in &weights[2..] {
            let right = k.agg(l, on_right);
            sound(&k.bank, &[], &Rule::SumLe { left, right, fresh: FRESH }, Some(k.e));
        }
        // Another value sort: the keys are what is compared.
        let size = k.agg(f, one);
        sound(&k.bank, &[], &Rule::SumLe { left, right: size, fresh: FRESH }, Some(k.e));
        sound(&k.bank, &[], &Rule::SumLe { left: size, right: left, fresh: FRESH }, Some(k.e));
    }
    let weights = k.weights(None);
    for &on_left in &weights {
        for &on_right in &weights {
            let (left, right) = (k.agg(s, on_left), k.agg(s, on_right));
            sound(&k.bank, &[], &Rule::SumLe { left, right, fresh: FRESH }, Some(Bank::INT));
        }
    }
}

#[test]
fn a_member_weighs_at_most_the_sum_or_something_is_negative() {
    let mut k = Kit::new();
    let (m, x) = (k.var(0, k.counts), k.var(1, k.e));
    let (s, z) = (k.var(2, k.ints), k.var(3, Bank::INT));
    for (over, member, sort, weights) in [(m, x, k.e, k.weights(Some(k.e))), (s, z, Bank::INT, k.weights(None))] {
        for weight in weights {
            let sum = k.agg(over, weight);
            sound(&k.bank, &[], &Rule::SumMember { sum, member, fresh: FRESH }, Some(sort));
        }
    }
}

/// Every rule is applied by some test above, by the name of its variant.
#[test]
fn no_rule_is_without_a_model_test() {
    let cert = include_str!("../src/cert.rs");
    let rules = cert.split("pub enum Rule {").nth(1).and_then(|s| s.split("\n}").next()).unwrap();
    let names: BTreeSet<&str> = rules.lines().filter_map(|l| l.trim().split_once(" {").map(|(name, _)| name)).collect();
    assert_eq!(names.len(), 13);
    let tests = include_str!("model.rs");
    for name in names {
        assert!(tests.contains(&format!("&Rule::{name} {{")), "rule {name} has no model test");
    }
}
