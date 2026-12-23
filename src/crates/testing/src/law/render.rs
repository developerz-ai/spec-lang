//! A counterexample as text: the test to paste, the step it broke at, and what that step changed.

use super::verdict::{Verdict, verdict};
use crate::scenario::Ctx;
use crate::trace::TraceRun;
use spec_lang_diag::{Diag, Severity};
use spec_lang_engine::display::{call, show};
use spec_lang_engine::{Event, Value, World};
use spec_lang_ir::*;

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

/// The fewest steps of the run after which the law is false.
pub(super) fn broke_at(ctx: &Ctx<'_>, law: &LawDecl, run: &TraceRun, others: &[(String, Value)]) -> usize {
    (0..=run.steps.len())
        .find(|n| matches!(verdict(ctx, law, run, *n, others), Verdict::False))
        .unwrap_or(run.steps.len())
}

/// The counterexample as a pasteable test, that it broke at step `n`, and what changed.
pub(super) fn counterexample(
    ctx: &Ctx<'_>,
    law: &LawDecl,
    run: &TraceRun,
    others: &[(String, Value)],
    n: usize,
    from: usize,
) -> Diag {
    let prog = ctx.prog;
    let mut test = String::new();
    if let Some(w) = &run.start {
        let items: Vec<String> = w
            .states
            .iter()
            .enumerate()
            .map(|(i, v)| format!("  {} -> {},", prog.qualified(&prog.states[i].info), show(prog, v)))
            .collect();
        test.push_str(&format!("@given(\n{}\n)\n", items.join("\n")));
    }
    test.push_str(&format!("test {}_counterexample = {{\n", law.info.name));
    for (e, r) in &run.prefix {
        test.push_str(&format!("  {}\n", step_line(ctx, e, r)));
    }
    test.push_str("  // the trace starts here\n");
    for (e, r) in &run.steps {
        test.push_str(&format!("  {}\n", step_line(ctx, e, r)));
    }
    test.push('}');
    let size = run.prefix.len() + run.steps.len();
    let from_where = if run.start.is_some() { "from a random lawful world" } else { "from a reached world" };
    let mut d = Diag::new(
        Severity::Failure,
        "F-LAW",
        format!("law {} is false after {} call(s) {from_where}", law.info.name, size),
    )
        .with_span(law.body.span)
        .with_note(match run.start {
            Some(_) => "start: a random world its types and every law allow; no rule call was searched for that reaches it, so a missing state law is as likely as a bug".to_string(),
            None => "start: the initial world, then the calls above the trace".to_string(),
        })
        .with_note(format!("shrunk from {from} to {size} call(s):\n{test}"));
    if !others.is_empty() {
        let shown: Vec<String> = others.iter().map(|(k, v)| format!("{k} = {}", show(prog, v))).collect();
        d = d.with_note(format!("with {}", shown.join(", ")));
    }
    if n == 0 {
        d = d.with_note("false already at the start world");
    } else {
        let (e, r) = &run.steps[n - 1];
        d = d.with_note(format!("broke at step {n}: {}", step_line(ctx, e, r)));
        d = d.with_note(format!("changed: {}", diff(prog, &run.worlds[n - 1], &run.worlds[n])));
    }
    d
}

/// The state entries a step changed: `board.tasks[2]: absent -> Task(...)`.
fn diff(prog: &Program, before: &World, after: &World) -> String {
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
    if out.is_empty() { "nothing".to_string() } else { out.join("; ") }
}
