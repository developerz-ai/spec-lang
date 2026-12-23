//! What a law says of one trace, and the shortest prefix that breaks it.

use super::{Law, Others};
use crate::scenario::{Ctx, halt_diag};
use spec_lang_diag::{Diag, Severity};
use spec_lang_engine::display::show;
use spec_lang_engine::{Env, Halt, Halted, Interp, Trace, Value};
use spec_lang_ir::{LawDecl, Ty};
use spec_lang_world::Weight;
use std::rc::Rc;

/// Why a law does not hold.
#[derive(Clone, Debug)]
pub(crate) enum How {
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

    /// What stopped it, `None` where it is simply false.
    pub(super) fn stopped(self) -> Option<Diag> {
        match self {
            How::False => None,
            How::Stopped(d) => Some(d),
        }
    }

    /// Of a law without a trace: what it says with the values it was asked with.
    pub(crate) fn of_values(self, law: &LawDecl) -> Diag {
        match self {
            How::False => Diag::new(Severity::Failure, "F-LAW", format!("law {} is false", law.info.name))
                .with_span(law.body.span),
            How::Stopped(d) => d,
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

/// The law on every prefix of the trace, the empty one included: a trace is any finite one. Of the prefixes that break
/// it the heaviest is given, then the shortest. One that asks what comes after the trace is asked of all of it: what
/// comes after a prefix was not watched, and such traces are drawn short and long.
pub(super) fn judge(ctx: &Ctx<'_>, law: &Law<'_>, trace: &Trace, others: &Others) -> Option<Break> {
    if law.moves.ahead.is_some() {
        let how = ask(ctx, law.decl, Value::Trace(Rc::new(trace.clone())), others)?;
        return Some(Break { at: trace.steps.len(), how });
    }
    let prefix = |n: usize| Trace {
        steps: trace.steps[..n].to_vec(),
        states: trace.states[..=n].to_vec(),
        tail: trace.tail.clone(),
    };
    let ask = |n| ask(ctx, law.decl, Value::Trace(Rc::new(prefix(n))), others);
    if law.whole_decides && ask(trace.steps.len()).is_none() {
        return None;
    }
    let mut found: Option<Break> = None;
    for at in 0..=trace.steps.len() {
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

/// Whether what comes after the trace was watched for as long as anybody looks, and neither shows nor rules out what the
/// law asks of it.
pub(super) fn is_open(ctx: &Ctx<'_>, law: &Law<'_>, trace: &Trace, others: &Others) -> bool {
    matches!(answer(ctx, law.decl, Value::Trace(Rc::new(trace.clone())), others), Ok(None))
}

/// Why the law does not hold of a trace, the other parameters fixed.
pub(super) fn ask(ctx: &Ctx<'_>, law: &LawDecl, trace: Value, others: &Others) -> Option<How> {
    match answer(ctx, law, trace, others) {
        Ok(answer) => how(ctx, law, answer?),
        Err(d) => Some(How::Stopped(d)),
    }
}

/// What the law says of a trace; `None` where the trace leaves it open.
fn answer(ctx: &Ctx<'_>, law: &LawDecl, trace: Value, others: &Others) -> Result<Option<Halted<Value>>, Diag> {
    let mut it = ctx.interp()?;
    let mut env = Env::default();
    let mut others = others.iter();
    for p in &law.params {
        if matches!(p.ty, Ty::Trace(_)) {
            env.push(p.name, trace.clone());
        } else if let Some((_, v)) = others.next() {
            env.push(p.name, v.clone());
        }
    }
    Ok(match it.eval_in(&mut env, &law.body) {
        Err(Halt::Unknown) => None,
        answer => Some(answer),
    })
}

/// Why the claim of a law does not hold where its parameters are bound.
pub(crate) fn claim(ctx: &Ctx<'_>, law: &LawDecl, it: &mut Interp<'_>, env: &mut Env) -> Option<How> {
    how(ctx, law, it.eval_in(env, &law.body))
}

fn how(ctx: &Ctx<'_>, law: &LawDecl, answer: Halted<Value>) -> Option<How> {
    let body = &law.body;
    match answer {
        Ok(Value::Bool(true)) => None,
        Ok(Value::Bool(false)) => Some(How::False),
        Ok(v) => Some(How::Stopped(
            Diag::error("E-TYPE-MISMATCH", body.span, "a law is a Bool").with_expected("Bool", show(ctx.prog, &v)),
        )),
        Err(Halt::Fail(f)) => Some(How::Stopped(
            Diag::new(Severity::Failure, "F-LAW", format!("the law failed with {} instead of giving a Bool", f.name))
                .with_span(body.span),
        )),
        Err(h) => Some(How::Stopped(halt_diag(ctx.prog, h, Some(body.span)))),
    }
}
