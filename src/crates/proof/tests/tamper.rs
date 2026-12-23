//! Certificates that are wrong, on purpose.
//!
//! First every single change to a certificate that is right: none makes the
//! kernel accept the law's wrong twin, which has a counter-model. Then each
//! side condition of a rule by itself, with the false proof it is there to stop.
#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::Terms;
use common::laws::{self, Law};
use common::proof::{Proof, fact_ids, term_ids};
use spec_lang_proof::{
    Bank, Budget, Cert, Closing, FactId, Fault, Op, Problem, Rejected, Rule, Sort, SortId, Step, Term, TermId, check,
};

// ---- one change to a certificate

/// Every certificate with one change to `cert`: a step gone, twice, or in the
/// other order, a branch gone, or one number in a step or a term another one.
fn changed(cert: &Cert) -> Vec<Cert> {
    let mut all = Vec::new();
    let mut with = |change: &dyn Fn(&mut Cert)| {
        let mut other = cert.clone();
        change(&mut other);
        if other != *cert {
            all.push(other);
        }
    };
    for (n, step) in cert.steps.iter().enumerate() {
        with(&|c| _ = c.steps.remove(n));
        with(&|c| c.steps.insert(n, step.clone()));
        with(&|c| c.steps.truncate(n));
        with(&|c| c.steps.swap(n, (n + 1).min(cert.steps.len() - 1)));
        if let Some(end) = cert.steps[n..].iter().position(|s| matches!(s, Step::Close(_))) {
            with(&|c| _ = c.steps.drain(n..=n + end));
        }
        for other in changed_step(step) {
            with(&|c| c.steps[n] = other.clone());
        }
    }
    for (n, term) in cert.terms.iter().enumerate() {
        with(&|c| _ = c.terms.remove(n));
        for other in changed_term(term) {
            with(&|c| c.terms[n] = other.clone());
        }
    }
    all
}

/// Numbers close to one, and 0.
fn near(n: u32) -> [u32; 3] {
    [n.wrapping_sub(1), n.wrapping_add(1), 0]
}

fn changed_step(step: &Step) -> Vec<Step> {
    let mut all = Vec::new();
    let mut with = |change: &dyn Fn(&mut Step)| {
        let mut other = step.clone();
        change(&mut other);
        all.push(other);
    };
    for n in 0..fact_ids(&mut step.clone()).len() {
        for id in near(fact_ids(&mut step.clone())[n].0) {
            with(&|s| *fact_ids(s)[n] = FactId(id));
        }
    }
    let mut factors = |uses: &[(FactId, i128)], of: fn(&mut Step) -> &mut Vec<(FactId, i128)>| {
        for (n, &(_, by)) in uses.iter().enumerate() {
            for other in [by - 1, by + 1, -by, 0, i128::MAX] {
                with(&|s| of(s)[n].1 = other);
            }
            with(&|s| _ = of(s).remove(n));
        }
    };
    match step {
        Step::Close(Closing::Arith(uses)) => factors(uses, |s| match s {
            Step::Close(Closing::Arith(uses)) => uses,
            _ => unreachable!(),
        }),
        Step::Rule(Rule::Linear { uses, .. }) => factors(uses, |s| match s {
            Step::Rule(Rule::Linear { uses, .. }) => uses,
            _ => unreachable!(),
        }),
        Step::Close(Closing::Congruence(uses)) | Step::Rule(Rule::Congruence { uses, .. }) => {
            for n in 0..uses.len() {
                with(&|s| {
                    if let Step::Close(Closing::Congruence(uses)) | Step::Rule(Rule::Congruence { uses, .. }) = s {
                        uses.remove(n);
                    }
                });
            }
        }
        _ => {}
    }
    for which in 0..3 {
        let Some(&mut n) = numbers(&mut step.clone()).get_mut(which).map(|n| &mut **n) else { break };
        for other in near(n) {
            with(&|s| *numbers(s)[which] = other);
        }
    }
    if let Step::Rule(Rule::Linear { by, .. }) = step {
        for other in [by - 1, by + 1, -by] {
            with(&|s| {
                if let Step::Rule(Rule::Linear { by, .. }) = s {
                    *by = other;
                }
            });
        }
    }
    all
}

/// The terms, variables and positions a step names.
fn numbers(step: &mut Step) -> Vec<&mut u32> {
    match step {
        Step::Rule(Rule::Conjunct { at, .. }) => vec![at],
        Step::Rule(Rule::Witness { fresh, .. }) => vec![fresh],
        Step::Rule(Rule::Modulo { of, fresh }) => vec![&mut of.0, fresh],
        Step::Rule(Rule::Differ { left, right, fresh } | Rule::SumLe { left, right, fresh }) => {
            vec![&mut left.0, &mut right.0, fresh]
        }
        Step::Rule(Rule::SumMember { sum, member, fresh }) => vec![&mut sum.0, &mut member.0, fresh],
        other => term_ids(other).into_iter().map(|t| &mut t.0).collect(),
    }
}

fn changed_term(term: &Term) -> Vec<Term> {
    let mut all = Vec::new();
    let ops = match term.op.clone() {
        Op::Int(n) => vec![Op::Int(n - 1), Op::Int(n + 1)],
        Op::Scale(n) => vec![Op::Scale(n - 1), Op::Scale(-n)],
        Op::Mod(n) => vec![Op::Mod(n - 1), Op::Mod(-n)],
        Op::Var(n, s) => vec![Op::Var(n + 1, s), Op::Var(0, s)],
        Op::Bound(n, s) => vec![Op::Bound(n + 1, s), Op::Bound(0, s)],
        Op::Sel(c, n) => vec![Op::Sel(c, n + 1), Op::Sel(c, 0)],
        Op::And => vec![Op::Or],
        Op::Or => vec![Op::And],
        Op::Forall(s) => vec![Op::Exists(s)],
        Op::Exists(s) => vec![Op::Forall(s)],
        _ => Vec::new(),
    };
    all.extend(ops.into_iter().map(|op| Term { op, args: term.args.clone() }));
    for n in 0..term.args.len() {
        for id in near(term.args[n].0) {
            let mut args = term.args.clone();
            args[n] = TermId(id);
            all.push(Term { op: term.op.clone(), args });
        }
    }
    all
}

#[test]
fn no_change_to_a_certificate_proves_the_wrong_twin() {
    let (mut tried, mut kept) = (0, 0);
    for Law { name, problem, cert, wrong, .. } in laws::all() {
        let all = changed(&cert);
        // All of a short certificate's, and an even spread of a long one's.
        let stride = (all.len() * cert.steps.len() / 6_000).max(1);
        for other in all.iter().step_by(stride) {
            assert!(check(&wrong, other, Budget::default()).is_err(), "{name}: the wrong twin has a proof: {other:?}");
            tried += 1;
            kept += usize::from(check(&problem, other, Budget::default()).is_ok());
        }
    }
    println!("{tried} changed certificates, {kept} still prove the law");
    assert!(tried > 1_500, "{tried}");
    // A change that does no harm names one fact in place of another that says the same.
    assert!(kept * 20 < tried, "{kept} of {tried} changes were not noticed");
}

// ---- one side condition at a time

struct Goal(Bank);

impl Terms for Goal {
    fn bank(&mut self) -> &mut Bank {
        &mut self.0
    }
}

impl Goal {
    fn new() -> Goal {
        Goal(Bank::new())
    }

    fn opaque(&mut self) -> SortId {
        self.sort(Sort::Opaque(0))
    }

    /// Replays the steps against `hyps` and the goal `false`.
    fn check(self, hyps: &[TermId], steps: &[Step]) -> Result<spec_lang_proof::Used, Rejected> {
        let problem = Problem { bank: self.0, hyps: hyps.to_vec(), goal: Bank::FALSE };
        check(&problem, &Cert { terms: Vec::new(), steps: steps.to_vec() }, Budget::default())
    }
}

fn at(step: usize, fault: Fault) -> Rejected {
    Rejected { step: Some(step), fault }
}

/// The fact a step adds on a branch with this many hypotheses, by the number of steps before it.
fn fact(hyps: usize, step: usize) -> FactId {
    FactId((hyps + 1 + step) as u32)
}

#[test]
fn two_unknowns_are_not_one() {
    // Some x is a, some x is not: with one name for both, a contradiction.
    for (second, accepted) in [(7, false), (6, false), (8, true)] {
        let mut g = Goal::new();
        let e = g.opaque();
        let (x, a) = (g.bound(0, e), g.t(Op::Lit(0, e), &[]));
        let same = g.eq(x, a);
        let other = g.not(same);
        let hyps = [g.exists(e, same), g.exists(e, other)];
        let steps = [
            Step::Rule(Rule::Witness { exists: FactId(0), fresh: 7 }),
            Step::Rule(Rule::Witness { exists: FactId(1), fresh: second }),
            Step::Close(Closing::Congruence(vec![fact(2, 0), fact(2, 1)])),
        ];
        let expected = if accepted { at(2, Fault::DoesNotFollow) } else { at(1, Fault::NotFresh(second)) };
        assert_eq!(g.check(&hyps, &steps), Err(expected));
    }
}

#[test]
fn a_made_up_name_is_not_one_of_the_problem() {
    let mut g = Goal::new();
    let e = g.opaque();
    let (x, y) = (g.bound(0, e), g.var(3, e));
    let same = g.eq(x, y);
    let other = g.not(same);
    let hyps = [g.exists(e, other)];
    let steps =
        [Step::Rule(Rule::Witness { exists: FactId(0), fresh: 3 }), Step::Close(Closing::Congruence(vec![fact(1, 0)]))];
    assert_eq!(g.check(&hyps, &steps), Err(at(0, Fault::NotFresh(3))));
}

#[test]
fn a_made_up_name_is_not_in_the_terms_of_its_own_rule() {
    // Each rule is false if its terms may speak of the variable: the map that differs from the empty one
    // only where nobody looks, the sum that outweighs another at a key chosen after both.
    let mut g = Goal::new();
    let e = g.opaque();
    let map = g.sort(Sort::Map(e, Bank::INT));
    let (empty, x, y, one) = (g.empty(map), g.var(5, e), g.var(0, e), g.int(1));
    let stored = g.store(empty, x, one);
    let (count, none) = (g.agg(stored, one), g.agg(empty, one));
    let n = g.var(5, Bank::INT);
    let rest = g.t(Op::Mod(2), &[n]);
    let rules = [
        Rule::Differ { left: stored, right: empty, fresh: 5 },
        Rule::Differ { left: empty, right: stored, fresh: 5 },
        Rule::SumLe { left: count, right: none, fresh: 5 },
        Rule::SumLe { left: none, right: count, fresh: 5 },
        Rule::SumMember { sum: none, member: x, fresh: 5 },
        Rule::SumMember { sum: count, member: y, fresh: 5 },
        Rule::Modulo { of: rest, fresh: 5 },
    ];
    for rule in rules {
        assert_eq!(Goal(g.0.clone()).check(&[], &[Step::Rule(rule)]), Err(at(0, Fault::NotFresh(5))));
    }
}

#[test]
fn a_name_made_up_on_one_branch_is_free_on_the_next() {
    let mut g = Goal::new();
    let e = g.opaque();
    let (p, x) = (g.var(2, Bank::BOOL), g.bound(0, e));
    let same = g.eq(x, x);
    let other = g.not(same);
    let hyps = [g.exists(e, other)];
    let named = Step::Rule(Rule::Witness { exists: FactId(0), fresh: 3 });
    let close = Step::Close(Closing::Congruence(vec![FactId(3)]));
    let steps = [Step::Cut(p), named.clone(), close.clone(), named, close];
    assert!(g.check(&hyps, &steps).is_ok());
}

#[test]
fn the_greatest_variable_number_leaves_no_fresh_one() {
    let mut g = Goal::new();
    let e = g.opaque();
    let (x, last) = (g.bound(0, e), g.var(u32::MAX, e));
    let same = g.eq(x, last);
    let hyps = [g.exists(e, same)];
    let steps = [Step::Rule(Rule::Witness { exists: FactId(0), fresh: u32::MAX })];
    assert_eq!(g.check(&hyps, &steps), Err(at(0, Fault::NotFresh(u32::MAX))));
}

#[test]
fn a_bound_variable_stays_with_its_binder() {
    // Every x differs from some y. At an open term that would say: some y differs from itself.
    let mut g = Goal::new();
    let e = g.opaque();
    let (outer, inner) = (g.bound(1, e), g.bound(0, e));
    let same = g.eq(outer, inner);
    let other = g.not(same);
    let some = g.exists(e, other);
    let every = g.forall(e, some);
    let (loose, n) = (g.bound(0, e), g.bound(0, Bank::INT));
    let nothing = g.t(Op::And, &[]);
    let truth = g.0.clone();
    for (rule, fault) in [
        (Rule::Instance { forall: FactId(0), at: loose }, Fault::Loose(loose)),
        (Rule::Instance { forall: FactId(0), at: nothing }, Fault::IllSorted),
    ] {
        assert_eq!(Goal(truth.clone()).check(&[every], &[Step::Rule(rule)]), Err(at(0, fault)));
    }
    // Nor is an open term a fact, by whatever door.
    let zero = g.int(0);
    let open = g.le(zero, n);
    assert_eq!(Goal(g.0.clone()).check(&[], &[Step::Cut(open)]), Err(at(0, Fault::Loose(open))));
    assert_eq!(Goal(g.0.clone()).check(&[open], &[]).map_err(|r| r.fault), Err(Fault::Loose(open)));
    let own = g.eq(open, open);
    let rule = Rule::Congruence { uses: vec![], gives: own };
    assert_eq!(Goal(g.0.clone()).check(&[], &[Step::Rule(rule)]), Err(at(0, Fault::Loose(own))));
    // A value put under two binders is still seen as itself.
    let mut p = Proof::of(&Problem { bank: g.0, hyps: vec![every], goal: Bank::FALSE });
    let x = p.var(4, e);
    let at_x = p.instance(FactId(0), x);
    let body = p.branch.bank.term(p.term(at_x)).unwrap().args[0];
    let (y, same) = (p.bound(0, e), p.branch.bank.term(body).unwrap().args[0]);
    assert_eq!(p.branch.bank.term(same).unwrap().args, [x, y]);
}

#[test]
fn a_forall_speaks_of_its_own_sort_only() {
    let mut g = Goal::new();
    let e = g.opaque();
    let (x, a, five) = (g.bound(0, e), g.var(0, e), g.int(5));
    // A function takes arguments of any sort, and is another function on each.
    let body = g.t(Op::App(0, Bank::BOOL), &[x]);
    let hyps = [g.forall(e, body)];
    let at = |at: TermId| Step::Rule(Rule::Instance { forall: FactId(0), at });
    let run = |step: Step| Goal(g.0.clone()).check(&hyps, &[step]);
    assert_eq!(run(at(five)), Err(Rejected { step: Some(0), fault: Fault::IllSorted }));
    assert_eq!(run(at(a)), Err(Rejected { step: None, fault: Fault::Unfinished }));
}

#[test]
fn a_fact_of_one_branch_is_not_known_on_the_next() {
    let mut g = Goal::new();
    let (p, q) = (g.var(0, Bank::BOOL), g.var(1, Bank::BOOL));
    let (either, not_p) = (g.or(&[p, q]), g.not(p));
    let close = |facts: &[u32]| Step::Close(Closing::Congruence(facts.iter().copied().map(FactId).collect()));
    // Facts: either, not p, the negated goal, then the case.
    let steps = [Step::Split(FactId(0)), close(&[1, 3]), close(&[1, 3])];
    assert_eq!(Goal(g.0.clone()).check(&[either, not_p], &steps), Err(at(2, Fault::DoesNotFollow)));
    let conjunct = Step::Rule(Rule::Congruence { uses: vec![FactId(3)], gives: p });
    let steps = [Step::Split(FactId(0)), conjunct, close(&[1, 4]), close(&[1, 4])];
    assert_eq!(g.check(&[either, not_p], &steps), Err(at(3, Fault::NoFact(FactId(4)))));
}

#[test]
fn every_branch_is_closed_and_nothing_follows() {
    let mut g = Goal::new();
    let p = g.var(0, Bank::BOOL);
    let not_p = g.not(p);
    let hyps = [p, not_p];
    let close = Step::Close(Closing::Congruence(vec![FactId(0), FactId(1)]));
    let run = |steps: &[Step]| Goal(g.0.clone()).check(&hyps, steps);
    assert!(run(std::slice::from_ref(&close)).is_ok());
    let unfinished = Err(Rejected { step: None, fault: Fault::Unfinished });
    assert_eq!(run(&[]), unfinished);
    assert_eq!(run(&[Step::Cut(p), close.clone()]), unfinished);
    assert!(run(&[Step::Cut(p), close.clone(), close.clone()]).is_ok());
    assert_eq!(run(&[close.clone(), close]), Err(at(1, Fault::Trailing)));
}

#[test]
fn a_step_takes_the_fact_it_is_for_and_no_other() {
    let mut g = Goal::new();
    let e = g.opaque();
    let (_, cons) = g.data(&[&[], &[e]]);
    let (p, a, x) = (g.var(0, Bank::BOOL), g.var(1, e), g.bound(0, e));
    let built = g.con(cons[1], &[a]);
    let same = g.eq(x, a);
    let and = g.and(&[p, p]);
    let facts = [
        and,
        g.or(&[p, p]),
        g.not(and),
        g.forall(e, same),
        g.exists(e, same),
        g.t(Op::Is(cons[1]), &[built]),
        p,
        g.eq(a, a),
        // True, though it has no parts: a split of it would leave no branch to close.
        g.and(&[]),
    ];
    let is = FactId(0);
    let steps = [
        Step::Rule(Rule::Conjunct { and: is, at: 0 }),
        Step::Split(is),
        Step::Rule(Rule::Negate { not: is }),
        Step::Rule(Rule::Instance { forall: is, at: a }),
        Step::Rule(Rule::Witness { exists: is, fresh: 9 }),
        Step::Rule(Rule::Shape { is }),
    ];
    for (n, step) in steps.iter().enumerate() {
        for (m, &fact) in facts.iter().enumerate() {
            let run = Goal(g.0.clone()).check(&[fact], std::slice::from_ref(step)).map_err(|r| r.fault);
            if n == m {
                assert_eq!(run, Err(Fault::Unfinished), "{step:?}");
            } else {
                assert!(matches!(run, Err(Fault::Needs(_))), "{step:?} on fact {m}: {run:?}");
            }
        }
    }
    // An `Or` of nothing is false: no branch is left.
    let none = g.or(&[]);
    assert!(g.check(&[none], &[Step::Split(is)]).is_ok());
}

#[test]
fn the_terms_of_a_certificate_are_numbered_by_it() {
    let mut g = Goal::new();
    let p = g.var(0, Bank::BOOL);
    let problem = Problem { bank: g.0, hyps: vec![p], goal: p };
    let steps = vec![Step::Close(Closing::Congruence(vec![FactId(0), FactId(1)]))];
    let with = |terms: Vec<Term>| {
        check(&problem, &Cert { terms, steps: steps.clone() }, Budget::default()).map_err(|r| r.fault)
    };
    let int = |n| Term { op: Op::Int(n), args: vec![] };
    assert!(with(vec![int(1), int(2)]).is_ok());
    assert!(matches!(with(vec![int(1), int(1)]), Err(Fault::Repeated(_))));
    assert_eq!(with(vec![Term { op: Op::Var(0, Bank::BOOL), args: vec![] }]), Err(Fault::Repeated(p)));
    // A term may name only terms before it, so none contains itself.
    let next = TermId(problem.bank.size() as u32 + 1);
    assert_eq!(with(vec![Term { op: Op::Not, args: vec![next] }]), Err(Fault::NoTerm(next)));
}

#[test]
fn what_was_used_is_told() {
    let mut g = Goal::new();
    let (p, q) = (g.var(0, Bank::BOOL), g.var(1, Bank::BOOL));
    let not_q = g.not(q);
    let problem = |hyps: Vec<TermId>, goal| Problem { bank: g.0.clone(), hyps, goal };
    let close = |ids: &[u32]| Cert {
        terms: vec![],
        steps: vec![Step::Close(Closing::Congruence(ids.iter().copied().map(FactId).collect()))],
    };
    let used = check(&problem(vec![q, p, q], p), &close(&[1, 3]), Budget::default()).unwrap();
    assert_eq!((used.hyps.into_iter().collect::<Vec<_>>(), used.goal), (vec![1], true));
    // Hypotheses that contradict each other prove anything. It shows if the proof is about them,
    let used = check(&problem(vec![q, not_q], p), &close(&[0, 1]), Budget::default()).unwrap();
    assert_eq!((used.hyps.into_iter().collect::<Vec<_>>(), used.goal), (vec![0, 1], false));
    // and does not if the proof names the goal.
    let used = check(&problem(vec![q, not_q], q), &close(&[0, 2]), Budget::default()).unwrap();
    assert_eq!((used.hyps.into_iter().collect::<Vec<_>>(), used.goal), (vec![0], true));
}

#[test]
fn sums_of_two_lists_are_not_compared_by_their_elements() {
    // [1, 1] has no element that is not in [1], and it is longer.
    let mut g = Goal::new();
    let ints = g.sort(Sort::Seq(Bank::INT));
    let bools = g.sort(Sort::Map(Bank::BOOL, Bank::INT));
    let numbers = g.sort(Sort::Map(Bank::INT, Bank::INT));
    let one = g.int(1);
    let sizes: Vec<TermId> = [ints, ints, bools, numbers]
        .into_iter()
        .enumerate()
        .map(|(n, sort)| {
            let over = g.var(n as u32, sort);
            g.agg(over, one)
        })
        .collect();
    for (left, right) in [(0, 1), (0, 3), (3, 0), (2, 3)] {
        let rule = Rule::SumLe { left: sizes[left], right: sizes[right], fresh: 9 };
        let refused = Goal(g.0.clone()).check(&[], &[Step::Rule(rule)]);
        assert!(matches!(refused, Err(Rejected { step: Some(0), fault: Fault::Needs(_) })), "{refused:?}");
    }
}

#[test]
fn an_order_is_not_turned_round_and_nothing_is_divided_by_zero() {
    let mut g = Goal::new();
    let (x, y) = (g.var(0, Bank::INT), g.var(1, Bank::INT));
    let (up, down) = (g.le(x, y), g.le(y, x));
    for (by, div) in [(-1, 1), (1, 0), (1, -1)] {
        let rule = Rule::Linear { uses: vec![(FactId(0), by)], by: div, gives: down };
        let refused = Goal(g.0.clone()).check(&[up], &[Step::Rule(rule)]);
        assert!(matches!(refused, Err(Rejected { step: Some(0), fault: Fault::Needs(_) })), "{refused:?}");
    }
    // An order does not give an equality, and a fact that relates no integers gives nothing.
    let same = g.eq(x, y);
    let (p, q) = (g.var(2, Bank::BOOL), g.var(3, Bank::BOOL));
    let alike = g.eq(p, q);
    for (hyp, fault) in [(up, Fault::DoesNotFollow), (Bank::TRUE, Fault::Needs("")), (alike, Fault::Needs(""))] {
        let rule = Rule::Linear { uses: vec![(FactId(0), 1)], by: 1, gives: same };
        let Err(refused) = Goal(g.0.clone()).check(&[hyp], &[Step::Rule(rule)]) else { panic!("accepted") };
        assert_eq!(std::mem::discriminant(&refused.fault), std::mem::discriminant(&fault));
    }
}

#[test]
fn a_sort_without_a_value_proves_nothing() {
    // No constructor at all, and one with no first value; and a sort declared and left there.
    let define: [fn(&mut Goal) -> SortId; 3] = [
        |g| g.data(&[]).0,
        |g| {
            let endless = g.0.declare().unwrap();
            g.0.define(endless, &[&[endless], &[Bank::INT, endless]]).unwrap();
            endless
        },
        |g| g.0.declare().unwrap(),
    ];
    for define in define {
        let mut g = Goal::new();
        let sort = define(&mut g);
        assert_eq!(g.check(&[], &[]), Err(Rejected { step: None, fault: Fault::Empty(sort) }));
    }
    // A tree of trees starts from one without branches.
    let mut g = Goal::new();
    let tree = g.0.declare().unwrap();
    let branches = g.sort(Sort::Seq(tree));
    g.0.define(tree, &[&[tree, tree], &[branches]]).unwrap();
    assert_eq!(g.check(&[], &[]).map_err(|r| r.fault), Err(Fault::Unfinished));
}
