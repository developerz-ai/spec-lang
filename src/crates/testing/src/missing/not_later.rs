//! `until <= w.at + LEASE`: a time that a state holds is never further ahead than a rule may put it. A drawn world has any
//! time there, and a law that says when something is over is false of one that lies years ahead.

use super::Candidate;
use super::way::{Kind, ways};
use crate::scenario::Ctx;
use spec_lang_engine::Value;
use spec_lang_ir::*;

/// One for each time a state holds: that it has passed, then that it is no further ahead than a constant of the program,
/// the shortest first.
pub(super) fn not_later(ctx: &Ctx<'_>, module: ModuleId) -> Vec<Candidate> {
    let prog = ctx.prog;
    let the_one = prog.only_state(module).map(|s| &prog.state(s).ty);
    if prog.states.iter().any(|s| s.info.name == "at") || the_one.is_some_and(|ty| has_an_at(prog, ty)) {
        return Vec::new();
    }
    let mut lengths: Vec<(i128, String)> = Vec::new();
    if let Ok(mut it) = ctx.interp() {
        for d in prog.own() {
            if let DeclRef::Const(c) = d
                && let Ok(Value::Time(length)) = it.eval_closed(&prog.constant(c).value)
                && let Some(name) = prog.name_in(module, d)
            {
                lengths.push((length, format!(" + {name}")));
            }
        }
    }
    lengths.sort();
    lengths.insert(0, (0, String::new()));
    let time = Kind { is: &|ty| *ty == Ty::Time, called: "when" };
    let ways = (0..).map(StateId).take(prog.states.len()).flat_map(|s| ways(prog, s, &time, false));
    ways.flat_map(|way| {
        let of = |(length, ahead): &(i128, String)| {
            let length = *length;
            let not_ahead = move |now: i128, v: &Value| !matches!(v, Value::Time(t) if *t > now.saturating_add(length));
            let law = way.law(prog, time.called, |v| format!("{v} <= w.at{ahead}"), move |w, v| not_ahead(w.now, v));
            let what = way.name(prog);
            Candidate {
                name: format!("{what}_is_not_far_ahead"),
                why: format!("no rule puts a time in {what} further ahead"),
                ..law
            }
        };
        lengths.iter().map(of).collect::<Vec<_>>()
    })
    .collect()
}

/// `w.at` may be this field, where the world stands for its one state.
fn has_an_at(prog: &Program, ty: &Ty) -> bool {
    let Ty::Named(t, _) = ty else { return false };
    matches!(&prog.ty(*t).def, TypeDef::Record(fields) if fields.iter().any(|f| f.name == "at"))
}
