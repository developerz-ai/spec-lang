//! Input made to break the checker and not a proof: too deep, too large, in a
//! circle, or not a term at all. Each is refused, or handled, without a panic.
#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{PLENTY, Terms};
use spec_lang_proof::{
    Bank, Branch, Budget, Cert, Closing, ConId, FactId, Fault, Op, Problem, Rejected, Rule, Sort, SortId, Step, TermId,
    check,
};

struct Goal(Bank);

impl Terms for Goal {
    fn bank(&mut self) -> &mut Bank {
        &mut self.0
    }
}

fn goal() -> Goal {
    Goal(Bank::new())
}

const DEEP: u32 = 20_000;

/// Runs on a stack that a recursion of any depth above a few hundred would overflow.
fn on_a_small_stack(run: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new().stack_size(256 * 1024).spawn(run).unwrap().join().unwrap();
}

fn close(facts: &[u32]) -> Step {
    Step::Close(Closing::Congruence(facts.iter().copied().map(FactId).collect()))
}

#[test]
fn a_deep_formula_does_not_reach_the_stack() {
    on_a_small_stack(|| {
        let mut g = goal();
        let p = g.var(0, Bank::BOOL);
        let mut t = p;
        for n in 0..DEEP {
            t = match n % 4 {
                0 | 1 => g.not(t),
                2 => g.and(&[Bank::TRUE, t]),
                _ => g.ite(t, Bank::TRUE, Bank::FALSE),
            };
        }
        let problem = Problem { bank: g.0, hyps: vec![t], goal: p };
        assert!(check(&problem, &Cert { terms: vec![], steps: vec![close(&[0, 1])] }, Budget::default()).is_ok());
        drop(problem);
    });
}

#[test]
fn a_deep_sum_does_not_reach_the_stack() {
    on_a_small_stack(|| {
        let mut g = goal();
        let x = g.var(0, Bank::INT);
        let mut t = x;
        for _ in 0..DEEP {
            t = g.plus(t, 1);
        }
        let far = g.plus(x, i128::from(DEEP));
        let same = g.le(t, far);
        let problem = Problem { bank: g.0, hyps: vec![], goal: same };
        let steps =
            vec![Step::Rule(Rule::Negate { not: FactId(0) }), Step::Close(Closing::Arith(vec![(FactId(1), 1)]))];
        assert!(check(&problem, &Cert { terms: vec![], steps }, Budget::default()).is_ok());
    });
}

#[test]
fn a_binder_over_many_binders_does_not_reach_the_stack() {
    on_a_small_stack(|| {
        let mut g = goal();
        let e = g.sort(Sort::Opaque(0));
        let map = g.sort(Sort::Map(e, Bank::INT));
        // The innermost body speaks of the outermost variable.
        let outer = g.bound(DEEP, e);
        let a = g.t(Op::Lit(0, e), &[]);
        let mut t = g.eq(outer, a);
        for n in 0..DEEP {
            t = if n % 2 == 0 { g.forall(e, t) } else { g.exists(e, t) };
        }
        let every = g.forall(e, t);
        // A sum whose weight is as deep.
        let value = g.bound(0, Bank::INT);
        let mut weight = value;
        for _ in 0..DEEP {
            weight = g.t(Op::Scale(-1), &[weight]);
        }
        let (m, k, one) = (g.var(0, map), g.var(1, e), g.int(1));
        let stored = g.store(m, k, one);
        let sum = g.agg(stored, weight);
        let problem = Problem { bank: g.0, hyps: vec![every], goal: Bank::FALSE };
        let mut branch = Branch::new(&problem, PLENTY).unwrap();
        branch.apply(&Rule::Instance { forall: FactId(0), at: a }).unwrap();
        branch.apply(&Rule::Read { of: sum }).unwrap();
    });
}

#[test]
fn a_long_proof_does_not_reach_the_stack() {
    on_a_small_stack(|| {
        let mut g = goal();
        let p = g.var(0, Bank::BOOL);
        let problem = Problem { bank: g.0, hyps: vec![p], goal: p };
        let mut steps = vec![Step::Cut(p); DEEP as usize];
        steps.extend(vec![close(&[0, 1]); DEEP as usize + 1]);
        let cert = Cert { terms: vec![], steps };
        assert!(check(&problem, &cert.clone(), Budget::default()).is_ok());
        let short = Cert { steps: cert.steps[1..].to_vec(), terms: vec![] };
        assert_eq!(check(&problem, &short, Budget::default()).map_err(|r| r.fault), Err(Fault::Trailing));
    });
}

#[test]
fn a_sum_of_shared_sums_is_read_once_per_term() {
    let mut g = goal();
    let x = g.var(0, Bank::INT);
    // Each term is the sum of the two before it, so a walk that goes down every path never ends.
    let mut all = vec![x, x];
    let mut times = vec![1_i128, 1];
    for n in 2..200 {
        all.push(g.add(all[n - 1], all[n - 2]));
        times.push(times[n - 1].saturating_add(times[n - 2]));
    }
    let same = g.t(Op::Scale(times[150]), &[x]);
    let zero = g.int(0);
    let gives = g.eq(all[150], same);
    let hyps = vec![g.le(all[199], zero)];
    let mut branch = Branch::new(&Problem { bank: g.0, hyps, goal: Bank::FALSE }, PLENTY).unwrap();
    branch.apply(&Rule::Linear { uses: vec![], by: 1, gives }).unwrap();
    // This one counts `x` more often than an `i128` can say.
    assert_eq!(branch.close(&Closing::Arith(vec![(FactId(0), 1)])), Err(Fault::Overflow));
}

#[test]
fn arithmetic_that_leaves_the_range_is_refused() {
    let mut g = goal();
    let (x, y) = (g.var(0, Bank::INT), g.var(1, Bank::INT));
    let (most, least) = (g.int(i128::MAX), g.int(i128::MIN));
    let more = g.plus(most, 1);
    let less = g.t(Op::Scale(-1), &[least]);
    let huge = g.t(Op::Scale(i128::MAX), &[x]);
    let facts = [g.le(more, x), g.le(less, x), g.le(huge, y), g.le(x, least), g.le(least, x)];
    let gives = g.le(x, y);
    let mut branch =
        Branch::new(&Problem { bank: g.0.clone(), hyps: facts.to_vec(), goal: Bank::FALSE }, PLENTY).unwrap();
    for (uses, fault) in [
        (vec![(0, 1)], Fault::Overflow),
        (vec![(1, 1)], Fault::Overflow),
        (vec![(2, 2)], Fault::Overflow),
        (vec![(2, 1), (2, 1)], Fault::Overflow),
        (vec![(3, 1)], Fault::Overflow),
        (vec![(4, i128::MAX)], Fault::Overflow),
        (vec![(4, 1)], Fault::DoesNotFollow),
    ] {
        let uses: Vec<(FactId, i128)> = uses.into_iter().map(|(n, by)| (FactId(n), by)).collect();
        assert_eq!(branch.close(&Closing::Arith(uses.clone())), Err(fault), "{uses:?}");
    }
    let rule = Rule::Linear { uses: vec![], by: i128::MAX, gives };
    assert_eq!(branch.apply(&rule), Err(Fault::DoesNotFollow));
    let rule = Rule::Linear { uses: vec![(FactId(2), 1)], by: i128::MAX, gives };
    assert_eq!(branch.apply(&rule), Err(Fault::DoesNotFollow));
    // The remainder's bounds stay within the range for every divisor.
    for m in [i128::MAX, i128::MIN, 1, -1] {
        let of = Goal(branch.bank.clone()).t(Op::Mod(m), &[x]);
        let mut bank = branch.bank.clone();
        assert_eq!(bank.add(Op::Mod(m), &[x]), Ok(of));
        branch.bank = bank;
        branch.apply(&Rule::Modulo { of, fresh: 50 + branch.facts().len() as u32 }).unwrap();
    }
}

#[test]
fn equalities_in_a_circle_end() {
    let mut g = goal();
    let e = g.sort(Sort::Opaque(0));
    let list = g.0.declare().unwrap();
    let cons = g.0.define(list, &[&[], &[e, list]]).unwrap();
    let ints = g.sort(Sort::Seq(e));
    let map = g.sort(Sort::Map(e, e));
    let (x, l, s, m) = (g.var(0, e), g.var(1, list), g.var(2, ints), g.var(3, map));
    let f = |g: &mut Goal, times: u32| (0..times).fold(x, |t, _| g.t(Op::App(0, e), &[t]));
    let (longer, pushed, stored) = (g.con(cons[1], &[x, l]), g.t(Op::Push, &[s, x]), g.store(m, x, x));
    let (once, third, fifth) = (f(&mut g, 1), f(&mut g, 3), f(&mut g, 5));
    let hyps = vec![g.eq(l, longer), g.eq(s, pushed), g.eq(m, stored), g.eq(third, x), g.eq(fifth, x)];
    let gives = g.eq(once, x);
    let mut branch = Branch::new(&Problem { bank: g.0.clone(), hyps, goal: Bank::FALSE }, PLENTY).unwrap();
    let all: Vec<FactId> = (0..5).map(FactId).collect();
    // f(f(f(x))) = x and f(f(f(f(f(x))))) = x, so f(x) = x.
    branch.apply(&Rule::Congruence { uses: all.clone(), gives }).unwrap();
    assert_eq!(branch.apply(&Rule::Congruence { uses: vec![FactId(3)], gives }), Err(Fault::DoesNotFollow));
    // No list holds itself, but equality alone does not say so.
    assert_eq!(branch.close(&Closing::Congruence(all)), Err(Fault::DoesNotFollow));
    // A sum does: a sequence is one longer than itself.
    let one = g.int(1);
    let sizes = [g.agg(pushed, one), g.agg(s, one)];
    let same = g.eq(sizes[0], sizes[1]);
    branch.bank = g.0;
    let read = branch.apply(&Rule::Read { of: sizes[0] }).unwrap();
    let same = branch.apply(&Rule::Congruence { uses: vec![FactId(1)], gives: same }).unwrap();
    assert_eq!(branch.close(&Closing::Arith(vec![(read, -1), (same, 1)])), Ok(()));
}

#[test]
fn what_is_not_well_sorted_is_not_a_term() {
    let mut g = goal();
    let (e, other) = (g.sort(Sort::Opaque(0)), g.sort(Sort::Opaque(1)));
    let (data, cons) = g.data(&[&[], &[Bank::INT, e]]);
    let (_, foreign) = g.data(&[&[Bank::INT]]);
    let map = g.sort(Sort::Map(e, Bank::INT));
    let seq = g.sort(Sort::Seq(e));
    let (p, n, x, y) = (g.var(0, Bank::BOOL), g.var(1, Bank::INT), g.var(2, e), g.var(3, other));
    let (d, m, s) = (g.var(4, data), g.var(5, map), g.var(6, seq));
    let (b0, key) = (g.bound(0, Bank::INT), g.bound(1, Bank::BOOL));
    let positive = g.le(n, b0);
    let by_key = g.one_if(key);
    let ill: Vec<(Op, Vec<TermId>)> = vec![
        (Op::True, vec![p]),
        (Op::Not, vec![n]),
        (Op::Not, vec![]),
        (Op::Not, vec![p, p]),
        (Op::And, vec![p, n]),
        (Op::Or, vec![x]),
        (Op::Eq, vec![x, y]),
        (Op::Eq, vec![x]),
        (Op::Ite, vec![n, x, x]),
        (Op::Ite, vec![p, x, y]),
        (Op::Int(1), vec![n]),
        (Op::Add, vec![n, p]),
        (Op::Scale(2), vec![x]),
        (Op::Mod(0), vec![n]),
        (Op::Mod(2), vec![p]),
        (Op::Le, vec![x, x]),
        (Op::Var(0, e), vec![x]),
        // Two literals of a sort with fewer values than names would be a contradiction.
        (Op::Lit(0, Bank::BOOL), vec![]),
        (Op::Lit(0, Bank::INT), vec![]),
        (Op::Lit(0, data), vec![]),
        (Op::Lit(0, map), vec![]),
        (Op::Con(cons[1]), vec![n]),
        (Op::Con(cons[1]), vec![x, n]),
        (Op::Sel(cons[1], 2), vec![d]),
        (Op::Sel(cons[1], 0), vec![x]),
        (Op::Sel(foreign[0], 0), vec![d]),
        (Op::Is(foreign[0]), vec![d]),
        (Op::Empty(e), vec![]),
        (Op::Has, vec![m, n]),
        (Op::Has, vec![d, x]),
        (Op::Get, vec![s, x]),
        (Op::Get, vec![m, y]),
        (Op::Store, vec![m, x, x]),
        (Op::Store, vec![m, x]),
        (Op::Store, vec![s, x, n]),
        (Op::Remove, vec![s, x]),
        (Op::Push, vec![m, x]),
        (Op::Push, vec![s, n]),
        (Op::Concat, vec![m, m]),
        (Op::Forall(Bank::INT), vec![n]),
        // The variable is an `Int` in the body and something else at its binder.
        (Op::Forall(e), vec![positive]),
        (Op::Exists(Bank::BOOL), vec![positive]),
        (Op::Agg, vec![d, n]),
        (Op::Agg, vec![m, p]),
        (Op::Agg, vec![m, by_key]),
        (Op::Agg, vec![s, b0]),
        (Op::Bound(0, e), vec![x]),
    ];
    for (op, args) in ill {
        let size = g.0.size();
        assert_eq!(g.0.add(op.clone(), &args), Err(Fault::IllSorted), "{op:?} of {args:?}");
        assert_eq!(g.0.size(), size);
    }
    let (no_sort, no_term, no_con) = (SortId(99), TermId(9999), ConId(99));
    assert_eq!(g.0.add(Op::Not, &[no_term]), Err(Fault::NoTerm(no_term)));
    assert_eq!(g.0.add(Op::Con(no_con), &[]), Err(Fault::NoCon(no_con)));
    for op in [Op::Var(0, no_sort), Op::Bound(0, no_sort), Op::App(0, no_sort), Op::Empty(no_sort), Op::Lit(0, no_sort)]
    {
        assert_eq!(g.0.add(op, &[]), Err(Fault::IllSorted));
    }
    assert_eq!(g.0.sort(Sort::Seq(no_sort)), Err(Fault::NoSort(no_sort)));
    assert!(g.0.sort(Sort::Data(7)).is_err());
    assert_eq!(g.0.define(data, &[&[]]), Err(Fault::Redefined(data)));
    assert!(g.0.define(e, &[&[]]).is_err());
}

#[test]
fn a_name_from_nowhere_is_refused_in_every_step() {
    let mut g = goal();
    let p = g.var(0, Bank::BOOL);
    let problem = Problem { bank: g.0, hyps: vec![p], goal: p };
    let (t, f) = (TermId(9999), FactId(9999));
    let by_term = [
        Step::Cut(t),
        Step::Rule(Rule::Congruence { uses: vec![], gives: t }),
        Step::Rule(Rule::Linear { uses: vec![], by: 1, gives: t }),
        Step::Rule(Rule::Exhaust { of: t }),
        Step::Rule(Rule::Modulo { of: t, fresh: 9 }),
        Step::Rule(Rule::Read { of: t }),
        Step::Rule(Rule::Differ { left: t, right: t, fresh: 9 }),
        Step::Rule(Rule::SumLe { left: t, right: t, fresh: 9 }),
        Step::Rule(Rule::SumMember { sum: t, member: t, fresh: 9 }),
    ];
    let by_fact = [
        Step::Split(f),
        close(&[0, f.0]),
        Step::Close(Closing::Arith(vec![(f, 1)])),
        Step::Rule(Rule::Conjunct { and: f, at: 0 }),
        Step::Rule(Rule::Negate { not: f }),
        Step::Rule(Rule::Congruence { uses: vec![f], gives: p }),
        Step::Rule(Rule::Linear { uses: vec![(f, 1)], by: 1, gives: p }),
        Step::Rule(Rule::Instance { forall: f, at: p }),
        Step::Rule(Rule::Witness { exists: f, fresh: 9 }),
        Step::Rule(Rule::Shape { is: f }),
    ];
    let run = |step: Step| check(&problem, &Cert { terms: vec![], steps: vec![step] }, Budget::default());
    for step in by_term {
        assert_eq!(run(step), Err(Rejected { step: Some(0), fault: Fault::NoTerm(t) }));
    }
    for step in by_fact {
        assert_eq!(run(step), Err(Rejected { step: Some(0), fault: Fault::NoFact(f) }));
    }
}
