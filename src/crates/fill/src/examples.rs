//! Where the checks come to a hole: what its locals and the world are there, and what the program says that has to come
//! of it.

use crate::bank::Example;
use crate::hole::{Hole, Stands};
use crate::judge::{EACH, is_quick};
use crate::said::Teller;
use spec_lang_engine::fill::{Fills, Reached};
use spec_lang_engine::watch::Allowance;
use spec_lang_engine::{Env, Interp, Value};
use spec_lang_ir::refs::decl_refs;
use spec_lang_ir::*;
use spec_lang_testing::{Check, Config, Sampler, Table, checks, reaching};
use spec_lang_types::Checked;
use spec_lang_world::Rng;
use std::collections::BTreeSet;
use std::sync::Arc;

/// Runs of one check up to the hole that count as examples where nothing says what they want.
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
    /// The program before anything has run.
    pub(crate) base: Interp<'p>,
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
        let leaning = leaning_on(p, hole.decl);
        let is_leaning = |d: DeclRef| leaning.contains(&d);
        let teller = Teller { program, hole, base: &base, leans: &is_leaning };
        let steps = Allowance { together: steps, each: EACH };
        let reached = reaching(program, config, steps, hole.at, ASKED, &|check| teller.said(check).answers(hole));
        let mut out = Examples {
            base: base.aside(),
            interps: Vec::new(),
            all: Vec::new(),
            asked: Vec::new(),
            wants: Vec::new(),
            leaning: checks(p).into_iter().filter(|c| is_leaning(c.decl())).collect(),
            reached: reached.iter().map(|(c, _)| *c).collect(),
        };
        out.leaning.sort_by_key(|c| c.kind());
        let quick = || reached.iter().filter(|(c, _)| is_quick(c));
        let mut others: Vec<&Reached> = Vec::new();
        for (check, at) in quick() {
            let said = teller.said(*check);
            for (n, there) in at.iter().enumerate().skip(said.before) {
                match said.wants.get(n) {
                    Some(want) if out.asked.len() < ASKED => {
                        out.asked.push(*check);
                        out.wants.push(want.clone());
                        out.add(base.standing(there), there.env.clone());
                    }
                    _ => others.push(there),
                }
            }
        }
        // Where some checks say what they want, only those are asked: the judge runs the others.
        if out.asked.is_empty() {
            others.clear();
            for (check, at) in quick().take(ASKED) {
                let Some(first) = at.first() else { continue };
                out.asked.push(*check);
                out.add(base.standing(first), first.env.clone());
                others.extend(&at[1..]);
            }
        }
        others.extend(reached.iter().filter(|(c, _)| !is_quick(c)).flat_map(|(_, at)| at.iter().take(RUNS)));
        others.into_iter().take(OTHERS).for_each(|r| out.add(base.standing(r), r.env.clone()));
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
        let is_leaning = |d: DeclRef| leaning.contains(&d);
        let teller = Teller { program, hole, base: &base, leans: &is_leaning };
        let mut out = Examples {
            base: base.aside(),
            interps: Vec::new(),
            all: Vec::new(),
            asked: Vec::new(),
            wants: Vec::new(),
            leaning: checks(p).into_iter().filter(|c| is_leaning(c.decl())).collect(),
            reached: Vec::new(),
        };
        out.leaning.sort_by_key(|c| c.kind());
        if let DeclRef::Fn(f) = hole.decl {
            for i in 0..p.func(f).cases.len().min(ASKED) {
                let check = Check::Row(Table::Fn(f), i);
                let says = teller.said(check).wants.into_iter().next();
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

    pub(crate) fn add(&mut self, it: Interp<'p>, env: Env) {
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
