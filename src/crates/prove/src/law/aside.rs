//! A law that nothing here looks into: why, and what helps. `prove` makes no run of one, and `test` searches it.

use super::{Lack, steps};
use crate::encode::law::parts;
use spec_lang_ir::{Program, RuleId, RuleKind};
use spec_lang_lir::{Fall, Law, Lir};
use spec_lang_syntax::Span;
use std::collections::BTreeSet;

/// How many names a reason has. The others are counted.
const NAMED: usize = 3;

/// First what nobody can do anything about: a law that is told what helps is looked into with that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Aside {
    /// It compares two traces.
    Two,
    /// Something happens in its traces that nobody calls.
    ByItself,
    /// What a call leaves behind runs before a trace starts, too.
    Waits,
    /// A device changes what can be read between two calls.
    Device,
    /// What it asks is neither of each state nor of each step.
    Whole,
    Given,
}

impl Aside {
    pub fn of(lir: &Lir, law: &Law) -> Option<Aside> {
        if law.beside.is_some() {
            return Some(Aside::Two);
        }
        let steps = steps(law);
        if law.crash || !law.deadlines.is_empty() || law.caused.iter().any(|r| !steps.contains(r)) {
            return Some(Aside::ByItself);
        }
        if lir.kernel.as_ref().is_some_and(|k| !k.waits.is_empty() || !k.runs.is_empty()) {
            return Some(Aside::Waits);
        }
        if !lir.devices.is_empty() {
            return Some(Aside::Device);
        }
        if parts(law).is_none() {
            return Some(Aside::Whole);
        }
        (!law.given.is_empty()).then_some(Aside::Given)
    }

    pub fn lack(self, prog: &Program, lir: &Lir, law: &Law) -> Lack {
        let (why, helps) = match self {
            Aside::Two => (
                "it compares two traces".into(),
                "nobody can prove that today: a proof is of one trace, by what a law asks of each state or of each step",
            ),
            Aside::ByItself => (
                format!("in its traces something happens that nobody calls: {}", by_itself(prog, lir, law)),
                "nobody can prove such a law today: a proof is of calls",
            ),
            Aside::Waits => (
                format!("something waits in this program, and may run before a trace starts: {}", waiting(prog, lir)),
                "nobody can prove a law of such a program today: a proof is of calls",
            ),
            Aside::Device => (
                format!("a device changes what is read between two calls: {}", devices(prog, lir)),
                "nobody can prove a law of such a program today: a proof is of calls",
            ),
            Aside::Whole => (
                "it says something of a trace as a whole".into(),
                "what `t.states.all(..)` asks of each state and `t.steps.all(..)` of each step can be proven: a law that \
                 says it so is looked into",
            ),
            Aside::Given => (
                "its traces start from its `@given`".into(),
                "without the `@given` it is looked into, from every world that the other laws allow",
            ),
        };
        Lack { why, helps: helps.into() }
    }
}

/// The deadlines, the rules that an event or a run leads to, and a crash.
fn by_itself(prog: &Program, lir: &Lir, law: &Law) -> String {
    let deadline = |(f, edge): &(_, u32)| {
        let flow = lir.flow(*f);
        let edge = flow.edges.get(*edge as usize)?;
        let says = prog.sources.slice(edge.span).split_whitespace().collect::<Vec<_>>().join(" ");
        Some(at(prog, &format!("`{says}` of `{}`", flow.info.qualified), edge.span))
    };
    let falls = lir.kernel.iter().flat_map(|k| &k.falls);
    let expires: BTreeSet<RuleId> =
        falls.filter_map(|f| if let Fall::Deadline(r) = f { Some(*r) } else { None }).collect();
    let steps = steps(law);
    let crash = lir.kernel.as_ref().and_then(|k| k.crash);
    let caused = law.caused.iter().filter(|r| !steps.contains(r) && !expires.contains(r) && Some(**r) != crash);
    let crash = law.crash.then(|| "`crash()`, which it traces".to_string());
    few(law.deadlines.iter().filter_map(deadline).chain(caused.map(|r| rule(prog, lir, *r))).chain(crash))
}

fn waiting(prog: &Program, lir: &Lir) -> String {
    let kernel = lir.kernel.iter();
    let rules: BTreeSet<RuleId> =
        kernel.flat_map(|k| k.waits.iter().map(|w| w.rule).chain(k.runs.iter().map(|t| t.task))).collect();
    few(rules.into_iter().map(|r| rule(prog, lir, r)))
}

fn devices(prog: &Program, lir: &Lir) -> String {
    let registers = lir.devices.iter().map(|d| &lir.state(d.registers).info);
    few(registers.map(|i| at(prog, &format!("`{}`", i.qualified), i.span)))
}

fn rule(prog: &Program, lir: &Lir, r: RuleId) -> String {
    let d = lir.rule(r);
    let what = if d.kind == RuleKind::Task { "the task " } else { "" };
    at(prog, &format!("{what}`{}`", d.info.qualified), d.info.span)
}

/// `what`, and where it stands.
pub(super) fn at(prog: &Program, what: &str, span: Span) -> String {
    format!("{what} ({})", prog.sources.location(span))
}

fn few(all: impl Iterator<Item = String>) -> String {
    let all: Vec<String> = all.collect();
    let named = all.iter().take(NAMED).cloned().collect::<Vec<_>>().join(", ");
    match all.len().saturating_sub(NAMED) {
        0 => named,
        n => format!("{named} and {n} more"),
    }
}
