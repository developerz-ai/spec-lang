//! What a law says of one trace.

use crate::scenario::{Ctx, halt_diag};
use crate::trace::TraceRun;
use spec_lang_diag::{Diag, Severity};
use spec_lang_engine::display::show;
use spec_lang_engine::{Env, Halt, Value};
use spec_lang_ir::*;

/// What one evaluation of a law gave.
pub(super) enum Verdict {
    Holds,
    False,
    Broken(Diag),
}

/// Evaluate the law on the first `n` steps of a run, other parameters fixed.
pub(super) fn verdict(ctx: &Ctx<'_>, law: &LawDecl, run: &TraceRun, n: usize, others: &[(String, Value)]) -> Verdict {
    let Some((ti, _)) = law.trace() else {
        return Verdict::Broken(Diag::error("E-TYPE-MISMATCH", law.info.span, "a law needs a Trace parameter"));
    };
    let mut it = match ctx.interp() {
        Ok(it) => it,
        Err(d) => return Verdict::Broken(d),
    };
    let mut env = Env::default();
    let mut others = others.iter();
    for (i, p) in law.params.iter().enumerate() {
        if i == ti {
            env.push(&p.name, run.value(n));
        } else if let Some((name, v)) = others.next() {
            env.push(name, v.clone());
        }
    }
    match it.eval_in(&mut env, &law.body) {
        Ok(Value::Bool(true)) => Verdict::Holds,
        Ok(Value::Bool(false)) => Verdict::False,
        Ok(v) => Verdict::Broken(
            Diag::error("E-TYPE-MISMATCH", law.body.span, "a law is a Bool").with_expected("Bool", show(ctx.prog, &v)),
        ),
        Err(Halt::Fail(f)) => Verdict::Broken(
            Diag::new(Severity::Failure, "F-LAW", format!("the law failed with {} instead of giving a Bool", f.name))
                .with_span(law.body.span),
        ),
        Err(h) => Verdict::Broken(halt_diag(ctx.prog, h, Some(law.body.span))),
    }
}

/// Whether the law holds of the run's start world alone, for these parameters.
pub(super) fn holds_at_start(ctx: &Ctx<'_>, law: &LawDecl, run: &TraceRun, others: &[(String, Value)]) -> bool {
    matches!(verdict(ctx, law, run, 0, others), Verdict::Holds)
}
