//! Where the checks come to a hole: what its locals and the world are there, and what the program says that has to come
//! of it.

use crate::bank::Example;
use crate::hole::{Hole, Stands};
use crate::judge::{EACH, is_quick};
use spec_lang_engine::fill::{Fills, Reached};
use spec_lang_engine::watch::Allowance;
use spec_lang_engine::{Env, Interp, Value};
use spec_lang_ir::refs::decl_refs;
use spec_lang_ir::visit::walk_stmt;
use spec_lang_ir::*;
use spec_lang_testing::{Check, Config, Sampler, Table, checks, reaching};
use spec_lang_types::Checked;
use spec_lang_world::Rng;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Runs of one check up to the hole that count as examples.
const RUNS: usize = 4;
/// Examples whose answer is asked for: a set of them is a number of 64 bits.
const ASKED: usize = 32;
/// Drawn arguments, and further runs of the checks, by which terms are told apart that the examples do not tell apart.
const OTHERS: usize = 10;

/// What the hole itself has to give, as one check says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Want {
    Gives(Value),
    /// The name of the error, and its data where the check writes some.
    Fails(String, Vec<Value>),
}

pub(crate) struct Examples<'p> {
    /// One interpreter for each example, where it stands.
    pub(crate) interps: Vec<Interp<'p>>,
    /// Those of the short checks first, one for each.
    pub(crate) all: Vec<Example>,
    pub(crate) asked: Vec<Check>,
    /// What the hole has to give in each of the asked; empty where only a run can tell.
    pub(crate) wants: Vec<Want>,
    /// The checks that could come to the hole, the quick kinds first.
    pub(crate) leaning: Vec<Check>,
    /// The checks that were seen to come there.
    pub(crate) reached: Vec<Check>,
}

impl<'p> Examples<'p> {
    pub(crate) fn of(
        program: &'p Checked,
        hole: &Hole,
        config: Config,
        steps: u64,
        fills: &Arc<Fills>,
    ) -> Option<Self> {
        let p = &program.prog;
        let Ok(base) = Interp::with_fills(program, fills.clone()) else {
            return Some(Examples::of_rows(program, hole, config, fills));
        };
        let reached = reaching(program, config, Allowance { together: steps, each: EACH }, hole.at, RUNS);
        let leaning = leaning_on(p, hole.decl);
        let is_leaning = |d: DeclRef| leaning.contains(&d);
        let mut out = Examples {
            interps: Vec::new(),
            all: Vec::new(),
            asked: Vec::new(),
            wants: Vec::new(),
            leaning: checks(p).into_iter().filter(|c| is_leaning(c.decl())).collect(),
            reached: reached.iter().map(|(c, _)| *c).collect(),
        };
        out.leaning.sort_by_key(|c| c.kind());
        let quick = reached.iter().filter(|(c, at)| is_quick(c) && !at.is_empty());
        let says = |(c, _): &&(Check, Vec<Reached>)| Some((*c, want(p, hole, *c, &base, &is_leaning)?));
        let mut wants: BTreeMap<Check, Want> = quick.clone().filter_map(|one| says(&one)).take(ASKED).collect();
        // Where some checks say what they want, only those are asked: the judge runs the others.
        let is_known = !wants.is_empty();
        let is_asked = |c: &Check| if is_known { wants.contains_key(c) } else { is_quick(c) };
        for (check, at) in reached.iter().filter(|(c, _)| is_asked(c)).take(ASKED) {
            let Some(first) = at.first() else { continue };
            out.asked.push(*check);
            out.add(base.standing(first), first.env.clone());
        }
        let others = reached.iter().flat_map(|(c, at)| at.iter().skip(usize::from(out.asked.contains(c))));
        let others: Vec<&Reached> = others.collect();
        others.into_iter().take(OTHERS).for_each(|r| out.add(base.standing(r), r.env.clone()));
        out.wants.extend(out.asked.iter().filter_map(|c| wants.remove(c)));
        for env in drawn(program, hole, config) {
            out.add(base.aside(), env);
        }
        Some(out)
    }

    /// Where the initial world itself needs the hole no check comes to it before something stands there. What the rows
    /// of its own `fn` say is known all the same.
    fn of_rows(program: &'p Checked, hole: &Hole, config: Config, fills: &Arc<Fills>) -> Self {
        let p = &program.prog;
        let base = Interp::without_a_world(program, fills.clone());
        let leaning = leaning_on(p, hole.decl);
        let mut out = Examples {
            interps: Vec::new(),
            all: Vec::new(),
            asked: Vec::new(),
            wants: Vec::new(),
            leaning: checks(p).into_iter().filter(|c| leaning.contains(&c.decl())).collect(),
            reached: Vec::new(),
        };
        out.leaning.sort_by_key(|c| c.kind());
        if let DeclRef::Fn(f) = hole.decl {
            for i in 0..p.func(f).cases.len().min(ASKED) {
                let check = Check::Row(Table::Fn(f), i);
                let says = want(p, hole, check, &base, &|d| leaning.contains(&d));
                let (Some(want), Some(env)) = (says, row(p, f, i, &base)) else { continue };
                out.asked.push(check);
                out.wants.push(want);
                out.add(base.aside(), env);
            }
        }
        out.reached = out.asked.clone();
        for env in drawn(program, hole, config) {
            out.add(base.aside(), env);
        }
        out
    }

    fn add(&mut self, it: Interp<'p>, env: Env) {
        self.all.push(Example { at: self.interps.len(), env });
        self.interps.push(it);
    }
}

/// The locals of the call in row `i`; `None` when an argument itself comes to no value.
fn row(p: &Program, f: FnId, i: usize, base: &Interp<'_>) -> Option<Env> {
    let mut it = base.aside();
    let mut env = Env::default();
    for (n, x) in p.func(f).params.iter().enumerate() {
        let given = p.func(f).cases.get(i)?.args.get(n).and_then(Option::as_ref);
        env.push(x.name, it.eval_closed(given.or(x.default.as_ref())?).ok()?);
    }
    Some(env)
}

/// Every declaration that reaches `target` through what it names, itself included.
fn leaning_on(p: &Program, target: DeclRef) -> BTreeSet<DeclRef> {
    let refs = decl_refs(p);
    let mut found = BTreeSet::from([target]);
    loop {
        let more = refs.iter().filter(|(d, to)| !found.contains(d) && to.iter().any(|t| found.contains(t)));
        let more: Vec<DeclRef> = more.map(|(d, _)| *d).collect();
        if more.is_empty() {
            return found;
        }
        found.extend(more);
    }
}

/// Locals that somebody could have called with. Only where the hole is all of the body, or of a clause, are they the
/// parameters; and only a `fn` is asked without a world.
fn drawn(program: &Checked, hole: &Hole, config: Config) -> Vec<Env> {
    let p = &program.prog;
    let params = match (hole.stands, hole.decl) {
        (Stands::Inside, _) => return Vec::new(),
        (_, DeclRef::Fn(f)) => &p.func(f).params,
        (_, DeclRef::Rule(r)) => &p.rule(r).params,
        _ => return Vec::new(),
    };
    let mut sampler = Sampler::new(program, config, Allowance { together: u64::MAX, each: EACH });
    sampler.study(&mentions(p, hole.decl));
    let places: Vec<_> = params.iter().map(|x| sampler.place(x)).collect();
    let mut rng = Rng::new(config.seed);
    let Ok(mut it) = sampler.interp() else { return Vec::new() };
    let one = |_| {
        let values = sampler.values(&mut it, &mut rng, hole.at, &places).ok()?;
        let mut env = Env::default();
        params.iter().zip(values).for_each(|(x, v)| env.push(x.name, v));
        Some(env)
    };
    (0..OTHERS).filter_map(one).collect()
}

/// What `check` asks of the hole at the first call that comes to it: a row of the table of its own `fn`, or the first
/// step of a test that calls it. Of a hole inside something larger only a run tells, and of a clause that a call which
/// is refused may have passed.
fn want(p: &Program, hole: &Hole, check: Check, base: &Interp<'_>, leans: &dyn Fn(DeclRef) -> bool) -> Option<Want> {
    let expect = match check {
        Check::Row(Table::Fn(f), i) if DeclRef::Fn(f) == hole.decl => Some(&p.func(f).cases.get(i)?.expect),
        Check::Test(t) => first_step(p, t, hole.decl, leans)?,
        _ => return None,
    };
    let passes = || Some(Want::Gives(Value::Bool(true)));
    match hole.stands {
        Stands::Inside => return None,
        Stands::Guard if matches!(expect, Some(Expect::Fail(_))) => return None,
        Stands::Guard => return passes(),
        Stands::Body => {}
    }
    let mut it = base.aside();
    match expect? {
        Expect::Value(e) => it.eval_closed(e).ok().map(Want::Gives),
        Expect::Fail(f) => it.failure(&mut Env::default(), f).ok().map(|f| Want::Fails(f.name.clone(), f.data.clone())),
    }
}

/// The step of a test that is the first to come to `d`, when it is a call of `d` itself: what it expects, or that it
/// expects nothing.
fn first_step<'p>(
    p: &'p Program,
    t: TestId,
    d: DeclRef,
    leans: &dyn Fn(DeclRef) -> bool,
) -> Option<Option<&'p Expect>> {
    let test = p.test(t);
    // The world it begins in may have been there before.
    if test.given.iter().any(|g| matches!(g, Given::Test { test, .. } if leans(DeclRef::Test(*test)))) {
        return None;
    }
    let called = |e: &Expr| match &e.kind {
        ExprKind::Call { callee: Callee::Fn(f), .. } => Some(DeclRef::Fn(*f)),
        ExprKind::Call { callee: Callee::Rule(r), .. } => Some(DeclRef::Rule(*r)),
        _ => None,
    };
    for s in &test.body.stmts {
        let mut comes = 0;
        walk_stmt(p, s, &mut |e| comes += usize::from(called(e).is_some_and(leans)));
        if comes == 0 {
            continue;
        }
        return match &s.kind {
            StmtKind::Expect { subject, expect } if comes == 1 && called(subject) == Some(d) => Some(Some(expect)),
            StmtKind::Expr(e) if comes == 1 && called(e) == Some(d) => Some(None),
            _ => None,
        };
    }
    None
}
