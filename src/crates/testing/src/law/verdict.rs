//! What a law says of one trace, and the shortest prefix that breaks it.

use super::{Law, Others};
use crate::scenario::{Ctx, halt_diag};
use crate::trace::TraceRun;
use spec_lang_diag::{Diag, Severity};
use spec_lang_engine::display::show;
use spec_lang_engine::{Env, Halt, Trace, Value};
use spec_lang_ir::{LawDecl, Ty};
use spec_lang_world::Weight;
use std::rc::Rc;

/// Why a law does not hold of a trace.
#[derive(Clone, Debug)]
pub(super) enum How {
    False,
    /// It gives no Bool: a failure, an error, a hole.
    Stopped(Diag),
}

impl How {
    pub(super) fn weight(&self) -> Weight {
        match self {
            How::False => Weight::Failed,
            How::Stopped(d) => Weight::of(d.code),
        }
    }

    /// Whether two breaks are the same one, for whoever makes a counterexample smaller.
    pub(super) fn is_like(&self, other: &How) -> bool {
        match (self, other) {
            (How::False, How::False) => true,
            (How::Stopped(a), How::Stopped(b)) => a.code == b.code,
            _ => false,
        }
    }
}

/// A prefix that breaks a law.
#[derive(Clone, Debug)]
pub(super) struct Break {
    /// How many steps it has.
    pub(super) at: usize,
    pub(super) how: How,
}

/// The law on every prefix of the run, the empty one included: a trace is any finite one. Of the prefixes that break
/// it the heaviest is given, then the shortest.
pub(super) fn judge(ctx: &Ctx<'_>, law: &Law<'_>, run: &TraceRun, others: &Others) -> Option<Break> {
    let trace = run.trace();
    let prefix = |n: usize| Trace {
        steps: trace.steps[..n].to_vec(),
        states: trace.states[..=n].to_vec(),
        tail: trace.tail.clone(),
    };
    let ask = |n| ask(ctx, law.decl, Value::Trace(Rc::new(prefix(n))), others);
    if law.whole_decides && ask(run.steps.len()).is_none() {
        return None;
    }
    let mut found: Option<Break> = None;
    for at in 0..=run.steps.len() {
        let Some(how) = ask(at) else { continue };
        if found.as_ref().is_none_or(|b| b.how.weight() < how.weight()) {
            found = Some(Break { at, how });
        }
        if found.as_ref().is_some_and(|b| b.how.weight() == Weight::Failed) {
            break;
        }
    }
    found
}

/// Why the law does not hold of a trace, the other parameters fixed.
pub(super) fn ask(ctx: &Ctx<'_>, law: &LawDecl, trace: Value, others: &Others) -> Option<How> {
    let mut it = match ctx.interp() {
        Ok(it) => it,
        Err(d) => return Some(How::Stopped(d)),
    };
    let mut env = Env::default();
    let mut others = others.iter();
    for p in &law.params {
        if matches!(p.ty, Ty::Trace(_)) {
            env.push(&p.name, trace.clone());
        } else if let Some((name, v)) = others.next() {
            env.push(name, v.clone());
        }
    }
    let body = &law.body;
    match it.eval_in(&mut env, body) {
        Ok(Value::Bool(true)) => None,
        Ok(Value::Bool(false)) => Some(How::False),
        Ok(v) => Some(How::Stopped(
            Diag::error("E-TYPE-MISMATCH", body.span, "a law is a Bool").with_expected("Bool", show(ctx.prog, &v)),
        )),
        Err(Halt::Fail(f)) => Some(How::Stopped(
            Diag::new(Severity::Failure, "F-LAW", format!("the law failed with {} instead of giving a Bool", f.name))
                .with_span(body.span),
        )),
        Err(Halt::Unknown) => {
            Some(How::Stopped(Diag::unsupported(body.span, "a law that a trace neither shows nor rules out")))
        }
        Err(h) => Some(How::Stopped(halt_diag(ctx.prog, h, Some(body.span)))),
    }
}
