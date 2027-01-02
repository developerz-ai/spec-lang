//! What a handler answers one way in every trace of the laws: its pretend looks for the answer only at what a test tells
//! it, and no `@given` of a law says a word. A law is green then whatever a rule does with another answer.

use crate::program::causes::performs;
use crate::records::{changed, named};
use crate::refs::{Target, refs_of};
use crate::visit::{walk_block, walk_expr};
use crate::*;
use std::collections::BTreeSet;

/// An operation that is answered one way.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OneAnswer {
    pub op: Effect,
    /// The one that answers.
    pub pretend: PretendId,
    /// What the rules of the program call to get there, `http.call`: the operation itself, or what a library has before it.
    pub asked: String,
    pub told: Told,
    /// Whatever it is asked, the answer is the same.
    pub is_plain: bool,
}

/// What a test says for another answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Told {
    /// This operation of a test: `http.reply(503)`.
    Call(Effect),
    /// The pretend by its name, told this one of its configuration: `Bank(refuses: true)`.
    Config(usize),
}

/// Those that a trace of some law comes to, and where no law that comes there is told otherwise.
pub fn one_answers(p: &Program) -> Vec<OneAnswer> {
    let handlers = (0..).map(HandlerId).take(p.handlers.len());
    let all: Vec<OneAnswer> = handlers.flat_map(|h| of_handler(p, h)).collect();
    let mut found: Vec<OneAnswer> = Vec::new();
    let mut told_there: BTreeSet<HandlerId> = BTreeSet::new();
    for law in &p.laws {
        let Some((_, set)) = law.trace() else { continue };
        let asked = asks(p, &p.caused_by(set));
        for one in &all {
            let Some((_, by)) = asked.iter().find(|(op, _)| *op == one.op) else { continue };
            if tells(p, &law.given, one.op.handler, &mut BTreeSet::new()) {
                told_there.insert(one.op.handler);
            } else if !found.iter().any(|x| x.op == one.op) {
                found.push(OneAnswer { asked: by.clone(), ..one.clone() });
            }
        }
    }
    found.retain(|x| !told_there.contains(&x.op.handler));
    found
}

/// The operations of `h` that its own pretend answers from what only a test tells it.
fn of_handler(p: &Program, h: HandlerId) -> Vec<OneAnswer> {
    let handler = p.handler(h);
    let Some(id) = handler.pretend else { return Vec::new() };
    let pretend = p.pretend(id);
    let arms: Vec<(Effect, &HandlerOp, &PretendArm)> = (0..)
        .zip(&handler.ops)
        .zip(&pretend.arms)
        .filter_map(|((op, decl), arm)| Some((Effect { handler: h, op }, decl, arm.as_ref()?)))
        .collect();
    let (by_test, by_calls): (Vec<_>, Vec<_>) = arms.iter().partition(|(_, op, _)| op.kind == OpKind::Test);
    let moved: BTreeSet<Name> = by_calls.iter().flat_map(|(_, _, arm)| changed(p, &arm.body)).collect();
    let answer = |(op, decl, arm): &(Effect, &HandlerOp, &PretendArm)| {
        let reads = named(p, &arm.body);
        // The clock and other handlers give it another answer in time, as its own calls do.
        if decl.result.is_none() || !reads.is_disjoint(&moved) || has_effects(p, &arm.body) {
            return None;
        }
        let tells = by_test.iter().find(|(_, _, arm)| !changed(p, &arm.body).is_disjoint(&reads));
        let named = || pretend.config.iter().position(|c| reads.contains(&c.name));
        let told = tells.map(|(op, ..)| Told::Call(*op)).or_else(|| named().map(Told::Config))?;
        let is_plain = arm.params.iter().all(|name| !reads.contains(name));
        Some(OneAnswer { op: *op, pretend: id, asked: p.effect_name(*op), told, is_plain })
    };
    by_calls.iter().filter_map(answer).collect()
}

fn has_effects(p: &Program, e: &Expr) -> bool {
    let mut found = false;
    walk_expr(p, e, &mut |x| {
        found |= matches!(&x.kind, ExprKind::EffectRead(_) | ExprKind::Call { callee: Callee::Effect(_), .. });
    });
    found
}

/// Every operation that these rules come to, with what the program itself calls to get there.
fn asks(p: &Program, rules: &[RuleId]) -> Vec<(Effect, String)> {
    let is_own = |d: DeclRef| p.module(p.info(d).module).library.is_none();
    let mut out: Vec<(Effect, String)> = Vec::new();
    let mut todo: Vec<(DeclRef, Option<String>)> = rules.iter().map(|r| (DeclRef::Rule(*r), None)).collect();
    let mut seen: BTreeSet<DeclRef> = todo.iter().map(|(d, _)| *d).collect();
    while let Some((d, by)) = todo.pop() {
        for op in performs(p, d) {
            if !out.iter().any(|(x, _)| *x == op) {
                out.push((op, by.clone().unwrap_or_else(|| p.effect_name(op))));
            }
        }
        for r in refs_of(p, d) {
            let Target::Decl(to) = r.to else { continue };
            if seen.insert(to) {
                let by = by.clone().or_else(|| (!is_own(to)).then(|| p.qualified(p.info(to))));
                todo.push((to, by));
            }
        }
    }
    out
}

/// Whether something of this `@given`, or of a test that it names, says how `h` answers.
fn tells(p: &Program, given: &[Given], h: HandlerId, met: &mut BTreeSet<TestId>) -> bool {
    let is_told = |x: &Expr| {
        let ExprKind::Call { callee: Callee::Effect(e), .. } = &x.kind else { return false };
        e.handler == h && p.effect_op(*e).is_some_and(|op| op.kind == OpKind::Test)
    };
    given.iter().any(|g| match g {
        Given::Place { .. } => false,
        Given::Do { call, .. } => is_told(call),
        Given::Install { pretend, .. } => p.pretend(*pretend).handler == h,
        Given::Test { test, .. } => {
            let test = met.insert(*test).then(|| p.test(*test));
            test.is_some_and(|test| {
                let mut found = false;
                walk_block(p, &test.body, &mut |x| found |= is_told(x));
                found || tells(p, &test.given, h, met)
            })
        }
    })
}
