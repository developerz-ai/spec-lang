//! What a law says of its runs, and the shortest that break it.

use super::runs::Places;
use super::{Law, Others};
use crate::scenario::{Ctx, halt_diag};
use spec_lang_diag::{Diag, Severity};
use spec_lang_engine::display::show;
use spec_lang_engine::{Env, Halt, Halted, Interp, Value};
use spec_lang_ir::{LawDecl, Ty};
use spec_lang_world::Weight;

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

/// The place where a law breaks.
#[derive(Clone, Debug)]
pub(super) struct Break {
    /// Its number: of one run how many steps it has there, of two how many turns there were.
    pub(super) at: usize,
    pub(super) how: How,
}

/// The law on every prefix of the trace, the empty one included: a trace is any finite one. Two runs are asked about as
/// far as they had come after each turn. Of the places that break it the heaviest is given, then the first.
///
/// One that asks what comes after the trace is asked of all of it: what comes after a prefix was not watched, and such
/// traces are drawn short and long.
///
/// What is asked before two runs part is no case of a premise: anything is like itself.
pub(super) fn judge(ctx: &Ctx<'_>, law: &Law<'_>, places: &Places, others: &Others) -> Option<Break> {
    if law.moves.ahead.is_some() {
        let at = places.last();
        let how = ask(ctx, law.decl, &places.at(at), others)?;
        return Some(Break { at, how });
    }
    let ask = |at| {
        let asked = || ask(ctx, law.decl, &places.at(at), others);
        if at < places.parted { ctx.watched.by.apart(asked) } else { asked() }
    };
    if law.whole_decides && ask(places.last()).is_none() {
        return None;
    }
    let mut found: Option<Break> = None;
    for at in 0..=places.last() {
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
pub(super) fn is_open(ctx: &Ctx<'_>, law: &Law<'_>, places: &Places, others: &Others) -> bool {
    matches!(answer(ctx, law.decl, &places.at(places.last()), others), Ok(None))
}

/// Why the law does not hold of its traces, the other parameters fixed.
pub(super) fn ask(ctx: &Ctx<'_>, law: &LawDecl, traces: &[Value], others: &Others) -> Option<How> {
    match answer(ctx, law, traces, others) {
        Ok(answer) => how(ctx, law, answer?),
        Err(d) => Some(How::Stopped(d)),
    }
}

/// What the law says of its traces; `None` where they leave it open.
fn answer(ctx: &Ctx<'_>, law: &LawDecl, traces: &[Value], others: &Others) -> Result<Option<Halted<Value>>, Diag> {
    let mut it = ctx.interp()?;
    let mut env = Env::default();
    let (mut traces, mut others) = (traces.iter(), others.iter());
    for p in &law.params {
        let given = if matches!(p.ty, Ty::Trace(_)) { traces.next() } else { others.next().map(|(_, v)| v) };
        given.iter().for_each(|v| env.push(p.name, (*v).clone()));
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
