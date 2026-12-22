//! A counterexample as text: the test to paste, the step it broke at, and what that step changed.

use super::verdict::{Break, How};
use super::{Law, Others};
use crate::scenario::Ctx;
use crate::trace::{Next, Part, TraceRun};
use spec_lang_diag::contract::{Counterexample, Reached, Start};
use spec_lang_diag::{Diag, Severity};
use spec_lang_engine::display::{call, show};
use spec_lang_engine::machine::clock::Tie;
use spec_lang_engine::{Event, Value, World};
use spec_lang_ir::*;
use std::rc::Rc;

/// A step as a test writes it: `call;`, `call -> v;` or `call -> fail E;`.
fn step_line(ctx: &Ctx<'_>, e: &Event, reply: &Value) -> String {
    let c = call(ctx.prog, e);
    let inner = match reply {
        Value::Variant(_, _, xs) => xs.first().cloned().unwrap_or(Value::Unit),
        other => other.clone(),
    };
    match inner {
        Value::Unit => format!("{c};"),
        v => format!("{c} -> {};", show(ctx.prog, &v)),
    }
}

/// The lines of a part, and at which of them each of its steps stands: a call as a test makes it, and in a comment what
/// a test does not decide.
fn lines(ctx: &Ctx<'_>, part: &Part, steps: &[(Rc<Event>, Value)]) -> (Vec<String>, Vec<usize>) {
    let (mut lines, mut at) = (Vec::new(), Vec::new());
    for (choice, made, clock) in part.turns() {
        let what = match &choice.next {
            Next::Call(_) => "",
            Next::Ready(_) | Next::Advance(_) => "// then runs ",
            Next::Again(_) => "// once more runs ",
            Next::Due(_) => "// falls due ",
        };
        if clock.by != 0 {
            lines.push(format!("clock.advance({});", show(ctx.prog, &Value::Time(clock.by))));
        }
        lines.extend(clock.ties.iter().map(|tie| together(ctx.prog, tie)));
        for (e, r) in steps.get(made).unwrap_or_default() {
            at.push(lines.len());
            lines.push(format!("{what}{}", step_line(ctx, e, r)));
        }
    }
    (lines, at)
}

/// A test runs what falls due together as it stands in the source; the trace had another order, or a call in between.
fn together(prog: &Program, tie: &Tie) -> String {
    let name = |r: &RuleId| format!("`{}`", prog.rule(*r).info.name);
    let others: Vec<String> = tie.others.iter().map(name).collect();
    let at = show(prog, &Value::Time(tie.at));
    format!("// due together at {at}: {} first, then {}", name(&tie.first), others.join(" and "))
}

/// What breaks the law, with the run that shows it. The run ends where the law breaks; it had `from` calls when it was
/// found.
pub(super) fn counterexample(
    ctx: &Ctx<'_>,
    law: &Law<'_>,
    run: &TraceRun,
    others: &Others,
    broke: &Break,
    from: usize,
) -> Diag {
    let (prog, name) = (ctx.prog, &law.decl.info.name);
    let states = |w: &World| -> Vec<(String, String)> {
        prog.states.iter().zip(&w.states).map(|(s, v)| (prog.qualified(&s.info), show(prog, v))).collect()
    };
    let (prefix, _) = lines(ctx, &run.before, &run.prefix);
    let (trace, stands) = lines(ctx, &run.after, &run.steps);
    let mut test = String::new();
    if let Some(w) = &run.start {
        let given: Vec<String> = states(w).iter().map(|(state, v)| format!("  {state} -> {v},")).collect();
        test.push_str(&format!("@given(\n{}\n)\n", given.join("\n")));
    }
    test.push_str(&format!("test {name}_counterexample = {{\n"));
    if ctx.draws {
        // The test's own world would draw other numbers.
        test.push_str(&format!("  random.seed({});\n", run.seed));
    }
    prefix.iter().for_each(|call| test.push_str(&format!("  {call}\n")));
    test.push_str("  // the trace starts here\n");
    trace.iter().for_each(|call| test.push_str(&format!("  {call}\n")));
    // A test settles after each call, so the pasted one goes further than the run it shows.
    let waits = run.worlds.last().map_or(0, |w| w.flight.queue.len());
    if waits > 0 {
        test.push_str(&format!("  // here {waits} more wait to run; a test runs them before its next step\n"));
    }
    test.push('}');
    let size = run.prefix.len() + run.steps.len();
    let from_where = if run.start.is_some() { "from a random lawful world" } else { "from a reached world" };
    let mut d = match &broke.how {
        How::False => {
            let what = format!("law {name} is false after {size} call(s) {from_where}");
            Diag::new(Severity::Failure, "F-LAW", what).with_span(law.decl.body.span)
        }
        How::Stopped(d) => d.clone().with_note(format!("law {name} has no answer after {size} call(s) {from_where}")),
    };
    if run.start.is_some() {
        d = d.with_note(
            "nobody searched for calls that reach the start world: a missing state law is as likely as a bug",
        );
    }
    let changed = match (run.steps.last(), &run.worlds[..]) {
        (Some(_), [.., before, after]) => diff(prog, before, after),
        _ => Vec::new(),
    };
    d.counterexample = Some(Counterexample {
        replay: None,
        start: Start {
            world: run.worlds.first().map(states).unwrap_or_default(),
            reached: if run.start.is_some() { Reached::NotSearched } else { Reached::By(prefix) },
        },
        trace,
        // The line of the step it broke at, counted from 1; 0 is the start.
        broke_at: broke.at.checked_sub(1).and_then(|i| stands.get(i)).map_or(0, |line| line + 1),
        changed,
        with: others.iter().map(|(k, v)| (k.clone(), show(prog, v))).collect(),
        shrunk: (from, size),
        test,
    });
    match (broke.at, &broke.how, &run.start) {
        (0, How::False, Some(_)) => {
            d.with_note("only a law that is `t.states.all(..)` itself is assumed of a start world")
        }
        _ => d,
    }
}

/// The state entries a step changed: `board.tasks[2]: absent -> Task(...)`.
fn diff(prog: &Program, before: &World, after: &World) -> Vec<String> {
    let mut out = Vec::new();
    for (i, (b, a)) in before.states.iter().zip(&after.states).enumerate() {
        if b == a {
            continue;
        }
        let name = prog.qualified(&prog.states[i].info);
        match (b, a) {
            (Value::Map(mb), Value::Map(ma)) => {
                let keys: std::collections::BTreeSet<&Value> = mb.keys().chain(ma.keys()).collect();
                for k in keys {
                    let (x, y) = (mb.get(k), ma.get(k));
                    if x != y {
                        let s = |v: Option<&Value>| v.map_or("absent".to_string(), |v| show(prog, v));
                        out.push(format!("{name}[{}]: {} -> {}", show(prog, k), s(x), s(y)));
                    }
                }
            }
            _ => out.push(format!("{name}: {} -> {}", show(prog, b), show(prog, a))),
        }
    }
    out
}
