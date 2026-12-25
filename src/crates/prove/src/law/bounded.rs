//! Every trace there is, in a small world: from each start the laws allow, with each value of the law's other
//! parameters, each sequence of calls up to a length. A space without an end, or with more in it than the budget, is not
//! begun; of one covered in part nothing is said.

use super::judge::{Made, Verdict, verdict};
use super::values::{all, each};
use super::{Break, parts};
use crate::draw::{self, Decl, Start};
use crate::run::{LOOKS, Options};
use spec_lang_ir::{LawId, Program, RuleId, StateId};
use spec_lang_lir::eval::show::said;
use spec_lang_lir::eval::value::Value;
use spec_lang_lir::eval::{Machine, at_the_given};
use spec_lang_lir::facts::{Callee, Facts};
use spec_lang_lir::node::ExprKind;
use spec_lang_lir::prim::Prim;
use spec_lang_lir::{Law, Lir, Param, StateRole, set_of, walk};
use std::collections::BTreeSet;
use std::rc::Rc;

/// The longest trace anybody waits for.
const LONGEST: u32 = 16;
/// Values of one type, starts, and calls that can be made in one world.
const MOST: usize = 20_000;
/// Looks a call or a question costs beside the steps of its evaluation.
const COST: u64 = 100;

/// What was covered, counted while it ran.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bound {
    /// Calls in the longest trace.
    pub steps: u32,
    /// Starts, each with each set of values of the law's other parameters.
    pub values: u64,
    /// Longer traces come to no world that was not looked at.
    pub closed: bool,
}

impl std::fmt::Display for Bound {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = |n: u64| if n == 1 { "" } else { "s" };
        write!(f, "bounded({} step{}, ", self.steps, s(self.steps.into()))?;
        write!(f, "{} value{})", self.values, s(self.values))
    }
}

#[derive(Clone, Debug)]
pub enum Searched {
    Held(Bound),
    Broken(Break),
}

type World<'l> = Vec<Value<'l>>;
type Calling<'l> = (RuleId, Vec<Value<'l>>);

/// A world a trace starts from.
struct Begin<'l> {
    world: World<'l>,
    /// Calls lead there.
    reached: bool,
    /// Every law that may rule it out was asked in full, or it is reached.
    sure: bool,
}

/// A trace on its way.
struct Node<'l> {
    /// The one it goes on from.
    from: Option<usize>,
    /// The world its steps start from: the start, or the one before the last step where a law asks of each step alone.
    base: Rc<Vec<Value<'l>>>,
    /// Its last step. Those before it are the last steps of what it goes on from.
    made: Option<Made<'l>>,
    world: Rc<Vec<Value<'l>>>,
}

/// Where a law does not hold: of this trace, with these values of its other parameters.
struct Found {
    node: usize,
    others: usize,
    fails: bool,
}

struct Search<'l> {
    at: Machine<'l>,
    law: LawId,
    looks: u64,
    others: Vec<Vec<Value<'l>>>,
    /// The law asks of each state and each step alone, so it says the same of a step wherever that stands in a trace.
    alone: bool,
    nodes: Vec<Node<'l>>,
}

/// Every trace of a law up to a length; `None` where the world is not small, or not all of it can be seen, and where a
/// type has no value, so that there is nothing to run.
pub fn search(prog: &Program, lir: &Lir, facts: &Facts, l: LawId, options: Options) -> Option<Searched> {
    let law = lir.law(l);
    if !law.only_calls() || law.beside.is_some() || law.ahead {
        return None;
    }
    // In a trace of calls no time passes, in the program it does.
    let mut timed = false;
    walk::exprs(&law.body, &mut |e| {
        timed = timed || matches!(e.kind, ExprKind::Prim { op: Prim::StepAt | Prim::WorldAt, .. });
    });
    if timed {
        return None;
    }
    let states = of_calls_alone(lir, facts, law, &law.traced)?;
    let at = if law.given.is_empty() { Machine::new(lir).ok()? } else { at_the_given(lir, l).ok()? };
    let mut m = at.fork();
    let others = sets(&mut m, law.others())?;
    let calls = calls(&mut m, &law.traced)?;
    if others.is_empty() || !law.traced.iter().all(|r| calls.iter().any(|(of, _)| of == r)) {
        return None;
    }
    let looks = u64::from(options.steps) * LOOKS;
    let mut search = Search { at, law: l, looks, others, alone: parts(law).is_some(), nodes: Vec::new() };
    let starts = search.starts(prog, facts, &states)?;
    let runs = starts.len().checked_mul(search.others.len())?.checked_mul(calls.len().max(1))?;
    if u64::try_from(runs).ok()?.checked_mul(COST)? > search.looks {
        return None;
    }
    search.run(starts, &calls)
}

/// The states that calls of these rules and the law depend on. `None`: something else decides about them, too.
fn of_calls_alone(lir: &Lir, facts: &Facts, law: &Law, rules: &[RuleId]) -> Option<BTreeSet<StateId>> {
    let mut states = named(law);
    let rules = rules.iter().map(|r| facts.callee(Callee::Rule(*r)).clone());
    for e in rules.chain([facts.expr(&law.body)]) {
        if !e.ops.is_empty() || e.outside || e.blocks {
            return None;
        }
        states.extend(e.reads.iter().chain(&e.writes));
    }
    // Not the clock and what else the kernel keeps, not a device, and nothing that somebody owns: none is ever drawn.
    states.iter().all(|s| lir.states[s.index()].role == StateRole::Program).then_some(states)
}

/// The states that a law names in the worlds of its trace. Of any other it can only ask whether it changed.
pub(super) fn named(law: &Law) -> BTreeSet<StateId> {
    let mut out = BTreeSet::new();
    walk::exprs(&law.body, &mut |e| {
        if let ExprKind::WorldState { state, .. } = &e.kind {
            out.insert(*state);
        }
    });
    out
}

/// A value for each parameter, in every way there is.
fn sets<'l, 'a>(m: &mut Machine<'l>, params: impl Iterator<Item = &'a Param>) -> Option<Vec<Vec<Value<'l>>>> {
    let mut of = Vec::new();
    for p in params {
        // Nobody makes up a value that somebody owns.
        if p.owned.is_some() {
            return None;
        }
        of.push(all(m, &p.check, MOST)?);
    }
    each(&of, MOST)
}

/// Every call of these rules.
fn calls<'l>(m: &mut Machine<'l>, rules: &[RuleId]) -> Option<Vec<Calling<'l>>> {
    let mut out: Vec<Calling<'l>> = Vec::new();
    for &r in rules {
        let lir = m.lir;
        out.extend(sets(m, lir.rule(r).params.iter())?.into_iter().map(|args| (r, args)));
        few(out.len())?;
    }
    Some(out)
}

fn few(n: usize) -> Option<()> {
    (n <= MOST).then_some(())
}

impl<'l> Search<'l> {
    /// The worlds a trace may start from: those that no law rules out, and those that calls lead to. That of the program
    /// comes first.
    fn starts(&mut self, prog: &Program, facts: &Facts, states: &BTreeSet<StateId>) -> Option<Vec<Begin<'l>>> {
        let lir = self.at.lir;
        let law = lir.law(self.law);
        let first = self.at.world.clone();
        if law.trace.is_none() || !law.given.is_empty() {
            return Some(vec![Begin { world: first, reached: true, sure: true }]);
        }
        let matters = |i: usize| states.iter().any(|s| s.index() == i);
        let mut m = self.at.fork();
        let mut parts = Vec::new();
        for (i, s) in lir.states.iter().enumerate() {
            parts.push(if matters(i) { all(&mut m, &s.check, MOST)? } else { vec![first[i].clone()] });
        }
        let worlds = each(&parts, MOST)?;
        let leaned = super::leaned_on(lir, self.law);
        // Of one that is not looked into nobody knows what breaks it: it rules nothing out here either.
        let (mut allowed, mut sure) = (worlds.clone(), leaned.len() == law.starts_under.len());
        for &k in &leaned {
            let asked = lir.law(k);
            // One that cannot be asked in full rules nothing out here: more starts are tried than there are.
            let others = if named(asked).is_subset(states) { sets(&mut m, asked.others()) } else { None };
            let Some(others) = others else {
                sure = false;
                continue;
            };
            let mut kept = Vec::with_capacity(allowed.len());
            for w in allowed {
                let mut no = false;
                for with in &others {
                    no = no || self.ask(k, &w, with)? == Verdict::False;
                }
                if !no {
                    kept.push(w);
                }
            }
            allowed = kept;
        }
        // Where every world is allowed, those that calls lead to are among them.
        let mut reached = BTreeSet::from([first.clone()]);
        if allowed.len() < worlds.len() {
            // Also those that may break a law that was asked: it rules out no world that a call leads to.
            let rules: Vec<RuleId> = super::made_by(prog, lir, self.law, &leaned).into_iter().collect();
            of_calls_alone(lir, facts, law, &rules)?;
            let all = self.reached(&calls(&mut m, &rules)?)?;
            // What no call of the law reads, and it does not name, is one and the same for it.
            let plain =
                |w: World<'l>| (0..).zip(w).map(|(i, v)| if matters(i) { v } else { first[i].clone() }).collect();
            reached.extend(all.into_iter().map(plain));
        }
        let allowed: BTreeSet<World<'l>> = allowed.into_iter().filter(|w| !reached.contains(w)).collect();
        let mut starts: Vec<Begin<'l>> =
            reached.into_iter().map(|world| Begin { world, reached: true, sure: true }).collect();
        starts.sort_by_key(|b| b.world != first);
        starts.extend(allowed.into_iter().map(|world| Begin { world, reached: false, sure }));
        Some(starts)
    }

    /// Every world that calls of these lead to from the first one; `None` when there are more than can be seen.
    fn reached(&mut self, calls: &[Calling<'l>]) -> Option<BTreeSet<World<'l>>> {
        let first = self.at.world.clone();
        let (mut seen, mut work) = (BTreeSet::from([first.clone()]), vec![first]);
        while let Some(w) = work.pop() {
            for call in calls {
                let made = self.call(&w, call)?;
                if seen.insert(made.after.clone()) {
                    few(seen.len())?;
                    work.push(made.after);
                }
            }
        }
        Some(seen)
    }

    /// The step a call makes, the kernel's own states left as they were: nobody here reads what it counts. `None` when it
    /// makes none: it is stopped, or nobody can say how it ends.
    fn call(&mut self, before: &[Value<'l>], (r, args): &Calling<'l>) -> Option<Made<'l>> {
        let ran = draw::run(&self.at, Decl::Rule(*r), &Start { world: before.to_vec(), args: args.clone() });
        self.spend(ran.steps)?;
        let mut made = Made::of(&self.at, *r, before, args, &ran)?;
        for (s, (now, was)) in self.at.lir.states.iter().zip(made.after.iter_mut().zip(before)) {
            if s.role == StateRole::Kernel {
                now.clone_from(was);
            }
        }
        Some(made)
    }

    fn spend(&mut self, steps: u64) -> Option<()> {
        self.looks = self.looks.checked_sub(steps + COST)?;
        Some(())
    }

    /// What the law says of a trace without steps; `None` when nobody can say.
    fn ask(&mut self, l: LawId, world: &[Value<'l>], with: &[Value<'l>]) -> Option<Verdict> {
        let (said, took) = verdict(&self.at, l, world, &[], with, None);
        self.spend(took)?;
        (said != Verdict::None).then_some(said)
    }

    fn run(mut self, starts: Vec<Begin<'l>>, calls: &[Calling<'l>]) -> Option<Searched> {
        let law = self.at.lir.law(self.law);
        let mut bound = Bound { steps: 0, values: 0, closed: false };
        let mut seen: BTreeSet<Rc<Vec<Value<'l>>>> = BTreeSet::new();
        let mut level = Vec::new();
        for b in &starts {
            let w = Rc::new(b.world.clone());
            seen.insert(w.clone());
            self.nodes.push(Node { from: None, base: w.clone(), made: None, world: w });
            level.push(self.nodes.len() - 1);
        }
        for &n in &level {
            for i in 0..self.others.len() {
                if let Some(broken) = self.breaks(n, i)? {
                    return self.broken(broken, &starts);
                }
                bound.values += 1;
            }
        }
        while bound.steps < LONGEST && !level.is_empty() && law.trace.is_some() {
            let Some(next) = self.longer(&level, calls, self.alone.then_some(&mut seen)) else { break };
            match next {
                Ok(next) => level = next,
                Err(broken) => return self.broken(broken, &starts),
            }
            bound.steps += 1;
        }
        bound.closed = level.is_empty();
        (law.trace.is_none() || bound.steps > 0).then_some(Searched::Held(bound))
    }

    /// Every trace that is one call longer, or one of them that breaks the law; `None` when not all can be seen. Those
    /// to a world of `seen` add nothing.
    fn longer(
        &mut self,
        level: &[usize],
        calls: &[Calling<'l>],
        mut seen: Option<&mut BTreeSet<Rc<Vec<Value<'l>>>>>,
    ) -> Option<Result<Vec<usize>, Found>> {
        let mut next = Vec::new();
        for &n in level {
            for call in calls {
                let before = self.nodes[n].world.clone();
                let made = self.call(&before, call)?;
                let world = Rc::new(made.after.clone());
                let new = seen.as_mut().is_none_or(|seen| seen.insert(world.clone()));
                let base = if self.alone { before } else { self.nodes[n].base.clone() };
                self.nodes.push(Node { from: Some(n), base, made: Some(made), world });
                let id = self.nodes.len() - 1;
                for i in 0..self.others.len() {
                    if let Some(broken) = self.breaks(id, i)? {
                        return Some(Err(broken));
                    }
                }
                if new {
                    next.push(id);
                } else {
                    self.nodes.pop();
                }
            }
        }
        Some(Ok(next))
    }

    /// The steps from its base on.
    fn steps(&self, n: usize) -> Vec<&Made<'l>> {
        let mut steps: Vec<&Made<'l>> = Vec::new();
        let mut at = Some(n);
        while let Some(node) = at.map(|n| &self.nodes[n]) {
            steps.extend(&node.made);
            at = node.from.filter(|_| !self.alone);
        }
        steps.reverse();
        steps
    }

    /// The trace and the values with which the law does not hold of it, if it does not.
    fn breaks(&mut self, n: usize, i: usize) -> Option<Option<Found>> {
        let (said, took) = verdict(&self.at, self.law, &self.nodes[n].base, &self.steps(n), &self.others[i], None);
        self.spend(took)?;
        match said {
            Verdict::True => Some(None),
            Verdict::False | Verdict::Fails => Some(Some(Found { node: n, others: i, fails: said == Verdict::Fails })),
            Verdict::None => None,
        }
    }

    /// `None` where nobody can say that a trace may start there.
    fn broken(&self, found: Found, starts: &[Begin<'l>]) -> Option<Searched> {
        let lir = self.at.lir;
        let mut calls = Vec::new();
        // The starts are the first nodes, in their order.
        let mut n = found.node;
        while let (node, Some(from)) = (&self.nodes[n], self.nodes[n].from) {
            if let Some(made) = &node.made {
                let start = Start { world: Vec::new(), args: made.args.clone() };
                calls.push(draw::call(lir, Decl::Rule(made.rule), &start));
            }
            n = from;
        }
        calls.reverse();
        let begin = &starts[n];
        let with = lir.law(self.law).others().zip(&self.others[found.others]);
        begin.sure.then(|| {
            Searched::Broken(Break {
                calls,
                fails: found.fails,
                world: draw::world(&self.at, &Start { world: begin.world.clone(), args: Vec::new() }),
                with: with.map(|(p, v)| (p.name.clone(), said(lir, set_of(&p.labels), v))).collect(),
                reached: begin.reached,
            })
        })
    }
}
