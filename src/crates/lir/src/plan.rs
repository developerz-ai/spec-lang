//! What a program asks of a target beyond plain meaning, and what a target answers that cannot give it: a program is
//! never built with a claim, a place or a budget quietly dropped (`docs/idea/10-compiler-and-ir.md`).

use crate::facts::{Callee, Facts};
use crate::manifest::Named;
use crate::node::{Expr, ExprKind};
use crate::program::{Body, Info, Kernel, StateRole};
use crate::{Lir, Manifest, walk};
use spec_lang_diag::Diag;
use spec_lang_ir::{RuleId, RuleKind, StateId};
use spec_lang_syntax::Span;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Need {
    /// A machine body, an atomic place, a device, an owned value.
    Machine,
    /// `@alloc(none)`.
    NoAlloc,
    /// `@within` of a `fn` or a rule: a clock that measures it. That of a task is the kernel's.
    Within,
    /// Two places in one build.
    Places,
    /// `Replicated` below `linear`.
    Replicated,
    /// Events, timers, deadlines or tasks in an app: a kernel that runs in real time and survives a stop.
    Kernel,
    /// A foreign body in the target's language, when checks are linked.
    Foreign,
}

/// One need, and what asks for it.
#[derive(Clone, Debug)]
pub struct Asked {
    pub need: Need,
    /// The declaration, by its whole name.
    pub decl: String,
    pub at: Span,
    pub what: String,
}

/// What the app asks for: each need once, at the first declaration that has it. Without an app it is the program's
/// checks, which ask for nothing: a check runs in a world of its own, and every target has that.
pub fn needs(lir: &Lir, app: Option<&Manifest>) -> Vec<Asked> {
    let Some(app) = app else { return Vec::new() };
    let facts = Facts::of(lir);
    let mut asked: Vec<Asked> = Vec::new();
    let mut ask = |need: Need, info: &Info, what: &str| {
        if asked.iter().all(|a| a.need != need) {
            asked.push(Asked { need, decl: info.qualified.clone(), at: info.span, what: what.into() });
        }
    };
    let reached = reached(lir, &facts, app);
    let mut states: BTreeSet<StateId> = app.params.iter().flat_map(|p| &p.decls).filter_map(state).collect();
    for c in &reached {
        let fx = facts.callee(*c);
        states.extend(fx.reads.iter().chain(&fx.writes));
        let (info, body, budget) = match c {
            Callee::Fn(f) => (&lir.func(*f).info, &lir.func(*f).body, &lir.func(*f).budget),
            Callee::Rule(r) => (&lir.rule(*r).info, &lir.rule(*r).body, &lir.rule(*r).budget),
            Callee::Const(_) | Callee::Claim(_) => continue,
        };
        if matches!(body, Body::Machine(_)) {
            ask(Need::Machine, info, "a `machine` body");
        }
        if budget.no_alloc {
            ask(Need::NoAlloc, info, "`@alloc(none)`");
        }
        if budget.within.is_some() && !matches!(c, Callee::Rule(r) if lir.rule(*r).kind == RuleKind::Task) {
            ask(Need::Within, info, "`@within`, which nothing measures");
        }
        if let Some(what) = body.expr().and_then(real) {
            ask(Need::Kernel, info, what);
        }
        let Some(kernel) = &lir.kernel else { continue };
        if !of_kernel(lir, info) {
            if fx.writes.contains(&kernel.queue) {
                ask(Need::Kernel, info, "an event, which its listeners get after the commit");
            } else if fx.reads.contains(&kernel.now) {
                ask(Need::Kernel, info, "the time, `now()`");
            }
        }
        if let Callee::Rule(r) = c
            && let Some(what) = falls(kernel, *r)
        {
            ask(Need::Kernel, info, what);
        }
    }
    let rules = reached.iter().filter_map(|c| if let Callee::Rule(r) = c { Some(&lir.rule(*r).info) } else { None });
    let seen = states.iter().map(|s| lir.state(*s)).filter(|s| s.role != StateRole::Kernel);
    let mut infos = rules.chain(seen.clone().map(|s| &s.info)).filter(|i| !of_kernel(lir, i));
    // What names no place is where the app's target is.
    let first = infos.clone().next().map(|i| &i.place);
    if let Some(other) = infos.find(|i| Some(&i.place) != first) {
        ask(Need::Places, other, "a second place in one app");
    }
    for s in seen {
        match s.role {
            StateRole::Device => ask(Need::Machine, &s.info, "a state that is a device"),
            StateRole::Ledger(_) => ask(Need::Machine, &s.info, "a state of owned values"),
            StateRole::Program | StateRole::Kernel => {}
        }
        if s.level.is_some() {
            ask(Need::Replicated, &s.info, "a `Replicated` state that is read below `linear`");
        }
    }
    asked
}

fn state(d: &Named) -> Option<StateId> {
    if let Named::State(s) = d { Some(*s) } else { None }
}

fn of_kernel(lir: &Lir, i: &Info) -> bool {
    lir.kernel.as_ref().is_some_and(|k| lir.state(k.now).info.module == i.module)
}

/// What a body takes from the world outside of every test.
fn real(body: &Expr) -> Option<&'static str> {
    let mut found = None;
    walk::exprs(body, &mut |e| {
        if let ExprKind::Engine { .. } = e.kind {
            found = Some("a value of chance");
        }
    });
    found
}

/// What of the kernel calls a rule.
fn falls(k: &Kernel, r: RuleId) -> Option<&'static str> {
    if k.runs.iter().any(|t| t.task == r) {
        Some("a `task`")
    } else if k.timers.iter().any(|t| t.rule == r) {
        Some("a timer")
    } else {
        None
    }
}

/// Every declaration that runs in the app: what its own can call, and what those leave to the kernel.
pub fn reached(lir: &Lir, facts: &Facts, app: &Manifest) -> BTreeSet<Callee> {
    let named = app.params.iter().flat_map(|p| &p.decls).filter_map(|d| match d {
        Named::Rule(r) => Some(Callee::Rule(*r)),
        Named::Fn(f) => Some(Callee::Fn(*f)),
        _ => None,
    });
    let mut new: Vec<Callee> = named.chain(app.rules.iter().map(|r| Callee::Rule(*r))).collect();
    let mut found = BTreeSet::new();
    while let Some(c) = new.pop() {
        if found.insert(c) {
            new.extend(&facts.callee(c).calls);
            if let (Callee::Rule(r), Some(k)) = (c, &lir.kernel) {
                new.extend(left(lir, k, r).into_iter().map(Callee::Rule));
            }
        }
    }
    found
}

/// What a rule leaves behind: who waits for what it puts into the queue, the task of a run that it starts, and what the
/// end of a run of a task leaves.
fn left(lir: &Lir, k: &Kernel, r: RuleId) -> Vec<RuleId> {
    let starts = k.runs.iter().filter(|t| t.start == r).map(|t| t.task);
    let ends = k.runs.iter().filter(|t| t.task == r).flat_map(|t| [t.well, t.failed]);
    let mut found: Vec<RuleId> = starts.chain(ends).collect();
    if let Some(body) = lir.rule(r).body.expr() {
        walk::exprs(body, &mut |e| {
            if let ExprKind::Construct { ty, tag: Some(tag), .. } = &e.kind
                && *ty == k.item
            {
                found.extend(k.waits.get(*tag as usize).map(|w| w.rule));
            }
        });
    }
    found
}

/// One refusal per need the target does not take.
pub fn refuse(asked: &[Asked], target: &str, takes: &[Need]) -> Result<(), Vec<Diag>> {
    let refused = asked.iter().filter(|a| !takes.contains(&a.need));
    let refused: Vec<Diag> = refused
        .map(|a| Diag::unsupported(a.at, format!("{} for the target `{target}`", a.what)).with_decl(a.decl.clone()))
        .collect();
    if refused.is_empty() { Ok(()) } else { Err(refused) }
}
