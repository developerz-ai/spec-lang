//! A certificate is read from disk, so a small one must not be able to take
//! all the memory or all the time. It is refused with [`Fault::Budget`]
//! instead, and that refusal says nothing about the goal.
#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

mod common;

use spec_lang_proof::{
    Bank, Budget, Cert, Closing, FactId, Fault, Op, Problem, Rejected, Rule, Sort, SortId, Step, Term, TermId, check,
};
use std::process::Command;

/// Runs the attack in a process of its own that may not map more than 512 MiB. `test` is the name of the
/// test this is called from: the process runs that one test, and there the attack itself.
fn in_little_memory(test: &str, attack: impl FnOnce()) {
    const INSIDE: &str = "SPEC_LANG_PROOF_ATTACK";
    if cfg!(not(target_os = "linux")) || std::env::var_os(INSIDE).is_some() {
        return attack();
    }
    let run = "ulimit -v 524288 && exec \"$0\" --exact \"$1\"";
    let this = std::env::current_exe().unwrap();
    let out = Command::new("sh").args(["-c", run]).arg(this).arg(test).env(INSIDE, "1").output().unwrap();
    let said = String::from_utf8_lossy(&out.stdout) + String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success() && said.contains("1 passed"), "{said}");
}

/// A certificate for `False` from nothing.
struct Attack {
    problem: Problem,
    /// The number the next term gets.
    next: u32,
    cert: Cert,
}

impl Attack {
    fn new() -> Attack {
        let mut bank = Bank::new();
        bank.sort(Sort::Opaque(0)).unwrap();
        // The bank of the root's branch: True, False and Not(False).
        Attack { problem: Problem { bank, hyps: vec![], goal: Bank::FALSE }, next: 3, cert: Cert::default() }
    }

    fn sort(&mut self) -> SortId {
        self.problem.bank.sort(Sort::Opaque(0)).unwrap()
    }

    fn term(&mut self, op: Op, args: &[TermId]) -> TermId {
        self.cert.terms.push(Term { op, args: args.to_vec() });
        self.next += 1;
        TermId(self.next - 1)
    }

    fn fault(&self) -> Fault {
        check(&self.problem, &self.cert, Budget::default()).unwrap_err().fault
    }
}

#[test]
fn many_loose_variables_in_many_places() {
    in_little_memory("many_loose_variables_in_many_places", || {
        // Every argument has as many loose variables as there are arguments.
        let mut wide = Attack::new();
        let all: Vec<TermId> = (0..40_000).map(|n| wide.term(Op::Bound(n, Bank::BOOL), &[])).collect();
        let and = wide.term(Op::And, &all);
        let mut deep = Attack { problem: wide.problem.clone(), cert: wide.cert.clone(), ..wide };
        wide.term(Op::And, &vec![and; all.len()]);
        assert_eq!(wide.fault(), Fault::Budget);
        // Every term around it has them too.
        let mut around = and;
        for _ in 0..all.len() {
            around = deep.term(Op::Not, &[around]);
        }
        assert_eq!(deep.fault(), Fault::Budget);
    });
}

#[test]
fn one_wide_split_again_and_again() {
    in_little_memory("one_wide_split_again_and_again", || {
        let mut a = Attack::new();
        let or = a.term(Op::Or, &vec![Bank::TRUE; 30_000]);
        a.cert.steps = vec![Step::Split(FactId(1)); 30_000];
        a.cert.steps.insert(0, Step::Cut(or));
        // A split costs the same however many parts it leaves open.
        assert_eq!(a.fault(), Fault::Unfinished);
    });
}

#[test]
fn a_large_body_at_many_values() {
    in_little_memory("a_large_body_at_many_values", || {
        let (mut deep, mut wide) = (Attack::new(), Attack::new());
        let e = deep.sort();
        let x = deep.term(Op::Bound(0, e), &[]);
        let mut body = deep.term(Op::Eq, &[x, x]);
        for _ in 0..4_000 {
            body = deep.term(Op::Not, &[body]);
        }
        let x = wide.term(Op::Bound(0, e), &[]);
        let same = wide.term(Op::Eq, &[x, x]);
        let row = wide.term(Op::And, &vec![same; 4_000]);
        for (mut a, body) in [(deep, body), (wide, row)] {
            let every = a.term(Op::Forall(e), &[body]);
            a.cert.steps.push(Step::Cut(every));
            for n in 0..4_000 {
                let at = a.term(Op::Lit(n, e), &[]);
                a.cert.steps.push(Step::Rule(Rule::Instance { forall: FactId(1), at }));
            }
            assert_eq!(a.fault(), Fault::Budget);
        }
    });
}

#[test]
fn equalities_that_need_a_round_each() {
    in_little_memory("equalities_that_need_a_round_each", || {
        // y0, and y0 -> y1, y1 -> y2, ... in one `And`, numbered so that a round carries one link.
        let links = 1_000;
        let mut a = Attack::new();
        let ys: Vec<TermId> = (0..=links).map(|n| a.term(Op::Var(n, Bank::BOOL), &[])).collect();
        let nots: Vec<TermId> = ys.iter().map(|&y| a.term(Op::Not, &[y])).collect();
        let mut all = vec![ys[0]];
        for n in (0..links as usize).rev() {
            all.push(a.term(Op::Or, &[nots[n], ys[n + 1]]));
        }
        let and = a.term(Op::And, &all);
        a.cert.steps = vec![Step::Rule(Rule::Congruence { uses: vec![FactId(1)], gives: and }); 10_000];
        a.cert.steps.insert(0, Step::Cut(and));
        assert_eq!(a.fault(), Fault::Budget);
    });
}

#[test]
fn a_long_sum_used_many_times() {
    in_little_memory("a_long_sum_used_many_times", || {
        let mut a = Attack::new();
        let x = a.term(Op::Var(0, Bank::INT), &[]);
        let mut sum = x;
        for _ in 0..10_000 {
            sum = a.term(Op::Add, &[sum, x]);
        }
        let same = a.term(Op::Eq, &[sum, sum]);
        a.cert.steps = vec![Step::Cut(same), Step::Close(Closing::Arith(vec![(FactId(1), 1); 10_000]))];
        assert_eq!(a.fault(), Fault::Budget);
    });
}

/// With less than it takes a certificate is not checked, with just enough it is, and more changes nothing.
#[test]
fn a_budget_decides_whether_and_not_what() {
    let law = common::laws::all().swap_remove(0);
    let with = |cells, visits| check(&law.problem, &law.cert, Budget { cells, visits });
    let used = with(u64::MAX, u64::MAX).unwrap();
    let least = |enough: &dyn Fn(u64) -> bool| {
        let (mut no, mut yes) = (0, 1 << 20);
        while yes - no > 1 {
            let half = u64::midpoint(no, yes);
            *(if enough(half) { &mut yes } else { &mut no }) = half;
        }
        yes
    };
    let cells = least(&|n| with(n, u64::MAX).is_ok());
    let visits = least(&|n| with(u64::MAX, n).is_ok());
    assert_eq!(with(cells, visits), Ok(used));
    for short in [with(cells - 1, visits), with(cells, visits - 1), with(0, visits), with(cells, 0)] {
        assert!(matches!(short, Err(Rejected { fault: Fault::Budget, .. })), "{short:?}");
    }
}

#[test]
fn the_default_is_far_more_than_the_laws_take() {
    let Budget { cells, visits } = Budget::default();
    for law in common::laws::all() {
        let tenth = Budget { cells: cells / 10, visits: visits / 10 };
        assert!(check(&law.problem, &law.cert, tenth).is_ok(), "{}", law.name);
    }
}
