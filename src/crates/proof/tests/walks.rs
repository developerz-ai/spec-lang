//! Random proofs against the reference model.
//!
//! A walk fixes one model, makes random facts that are true in it, and lets
//! the kernel add whatever it accepts. Each added fact must be true too, once
//! the made-up variable has a suitable value, and no branch of true facts may
//! ever close.
#![allow(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::model::{Val, extend, free, models};
use common::proof::{Proof, subterms, term_ids};
use common::random::Gen;
use common::{PLENTY, Terms};
use spec_lang_proof::{Bank, Branch, Budget, Closing, FactId, Op, Problem, Rule, Step, TermId, check};
use std::collections::{BTreeMap, BTreeSet};

/// The rule's name, to count what was tried.
fn name(rule: &Rule) -> String {
    format!("{rule:?}").split(' ').next().unwrap_or_default().to_string()
}

#[test]
fn no_step_leaves_a_model_of_the_branch() {
    let mut accepted: BTreeMap<String, u32> = BTreeMap::new();
    let mut refused = 0;
    for seed in 0..700 {
        let mut gen_ = Gen::new(seed);
        let mut hyps: Vec<TermId> = (0..4).map(|_| gen_.formula(3)).collect();
        let mut model = gen_.model(&gen_.bank.clone(), &hyps);
        for hyp in &mut hyps {
            if !model.holds(&gen_.bank, *hyp) {
                *hyp = gen_.not(*hyp);
            }
        }
        let problem = Problem { bank: gen_.bank.clone(), hyps, goal: Bank::FALSE };
        let mut branch = Branch::new(&problem, PLENTY).unwrap();
        for _ in 0..24 {
            let rule = gen_.rule(&mut branch);
            // Terms the rule brings may have variables the model has no value for.
            let brought: Vec<TermId> = term_ids(&mut Step::Rule(rule.clone())).into_iter().map(|t| *t).collect();
            let brought = gen_.model(&branch.bank, &brought);
            for (var, value) in brought.vars {
                model.vars.entry(var).or_insert(value);
            }
            // The model's quantifiers range over small values only: skip an instance beyond them.
            if let Rule::Instance { at, .. } = rule
                && !small(&model.value(&branch.bank, at))
            {
                continue;
            }
            let before = branch.facts().to_vec();
            let Ok(id) = branch.apply(&rule) else {
                refused += 1;
                continue;
            };
            let fact = branch.facts()[id.0 as usize];
            let made_up: Vec<_> =
                free(&branch.bank, &[fact]).into_iter().filter(|v| !model.vars.contains_key(v)).collect();
            let known = extend(&branch.bank, &model, fact, &made_up);
            model = known.unwrap_or_else(|| panic!("seed {seed}: {rule:?} is false in {model:?}"));
            assert!(before.iter().all(|&f| model.holds(&branch.bank, f)), "seed {seed}: {rule:?} changed a fact");
            *accepted.entry(name(&rule)).or_default() += 1;
            let all = (0..branch.facts().len() as u32).map(FactId).collect();
            assert!(branch.close(&Closing::Congruence(all)).is_err(), "seed {seed}: closed a branch with a model");
            let uses = (0..branch.facts().len() as u32).map(|n| (FactId(n), gen_.rng.between(0, 2))).collect();
            assert!(branch.close(&Closing::Arith(uses)).is_err(), "seed {seed}: summed up to a contradiction");
        }
    }
    println!("{accepted:?}, refused {refused}");
    assert_eq!(accepted.len(), 13, "{accepted:?}");
    assert!(accepted.values().all(|&n| n >= 50), "{accepted:?}");
}

/// Equality reasoning on true facts, most of them equalities between terms that are equal by chance
/// and not by form: no conflict, and every class has one value.
#[test]
fn terms_of_one_class_have_one_value() {
    let mut joined = 0;
    for seed in 0..400 {
        let mut gen_ = Gen::new(seed);
        let terms: Vec<TermId> = (0..40).map(|_| gen_.any(3)).collect();
        let terms: Vec<TermId> = subterms(&gen_.bank, &terms).into_iter().collect();
        let model = gen_.model(&gen_.bank.clone(), &terms);
        let mut facts = Vec::new();
        while facts.len() < 12 {
            let (a, b) = (gen_.rng.pick(&terms), gen_.rng.pick(&terms));
            if gen_.bank.sort_of(a) != gen_.bank.sort_of(b) {
                continue;
            }
            let same = gen_.eq(a, b);
            if model.holds(&gen_.bank, same) {
                facts.push(same);
            } else if gen_.rng.below(8) == 0 {
                facts.push(gen_.not(same));
            }
        }
        let uses: Vec<FactId> = (0..facts.len() as u32).map(FactId).collect();
        let problem = Problem { bank: gen_.bank, hyps: facts, goal: Bank::FALSE };
        let mut branch = Branch::new(&problem, PLENTY).unwrap();
        let mut classes = branch.classes(&uses, &terms).unwrap();
        assert!(!classes.conflict(), "seed {seed}: a conflict, and {model:?} makes the facts true");
        let mut firsts: Vec<TermId> = Vec::new();
        for &t in &terms {
            let Some(&first) = firsts.iter().find(|&&first| classes.same(first, t)) else {
                firsts.push(t);
                continue;
            };
            joined += 1;
            assert_eq!(problem.bank.sort_of(first), problem.bank.sort_of(t), "seed {seed}");
            let (a, b) = (model.value(&problem.bank, first), model.value(&problem.bank, t));
            assert_eq!(a, b, "seed {seed}: {first:?} and {t:?} in one class");
        }
    }
    println!("{joined} terms joined to another");
    assert!(joined >= 5_000, "{joined}");
}

fn small(value: &Val) -> bool {
    match value {
        Val::Int(n) => n.abs() <= common::model::REACH,
        _ => true,
    }
}

#[test]
fn what_is_accepted_has_no_counter_model() {
    let (mut proved, mut long) = (0, 0);
    for seed in 0..300 {
        let mut gen_ = Gen::new(seed);
        let (hyps, goal) = gen_.claim();
        let problem = Problem { bank: gen_.bank.clone(), hyps, goal };
        let mut proof = Proof::of(&problem);
        if proof.search(BTreeSet::new(), &mut 20).is_err() {
            continue;
        }
        let cert = proof.cert();
        long += usize::from(cert.steps.len() > 1);
        check(&problem, &cert, Budget::default()).unwrap_or_else(|why| panic!("seed {seed}: {why}"));
        proved += 1;
        let all: Vec<TermId> = problem.hyps.iter().copied().chain([goal]).collect();
        let vars = free(&problem.bank, &all);
        let size: usize = vars.iter().map(|&(_, sort)| common::model::domain(&problem.bank, sort).len()).product();
        let models = if size <= 300 {
            models(&problem.bank, &vars, 2)
        } else {
            (0..300).map(|_| gen_.model(&problem.bank, &all)).collect()
        };
        for model in models {
            let holds = |&t: &TermId| model.holds(&problem.bank, t);
            assert!(!problem.hyps.iter().all(holds) || holds(&goal), "seed {seed}: proved, and false in {model:?}");
        }
    }
    println!("{proved} proved, {long} in more than one step");
    assert!(proved >= 100 && long >= 50, "{proved} proved, {long} long");
}

/// The search the test above rests on finds what is there, and nothing else.
#[test]
fn a_goal_that_is_false_somewhere_is_not_proved() {
    let mut gen_ = Gen::new(0);
    let (x, y) = (gen_.var(0, Bank::INT), gen_.var(1, Bank::INT));
    let (up, down) = (gen_.le(x, y), gen_.le(y, x));
    let goal = gen_.t(Op::Eq, &[x, y]);
    for (hyps, provable) in [(vec![up, down], true), (vec![up], false)] {
        let problem = Problem { bank: gen_.bank.clone(), hyps, goal };
        assert_eq!(Proof::of(&problem).search(BTreeSet::new(), &mut 100).is_ok(), provable);
    }
}
