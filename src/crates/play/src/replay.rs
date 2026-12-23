//! A test, or the counterexample of a law or a property, run again one step
//! at a time by the interpreter: each call, its reply, what happened inside
//! it, and the world after. Nothing here is read from a report.

use crate::explain;
use crate::shape::{arr, place, world};
use spec_lang_engine::display::{call, show, show_as, show_param};
use spec_lang_engine::{Env, Event, Flow, Halt, Halted, Interp, Step, Trace, Value};
use spec_lang_ir::*;
use spec_lang_testing::{BrokenTrace, Counterexample, Runner};
use spec_lang_types::Checked;
use spec_lang_wire::{Json, Object};
use std::rc::Rc;

/// `{from, start, steps, with, why?}`: how `decl` runs, on the case that
/// broke it when there is one. `None` when there is nothing to step through:
/// a table row, a law that holds, a `@given` world that cannot be built.
pub fn of(
    program: &Checked,
    runner: &mut Runner<'_>,
    decl: DeclRef,
    broken: Option<&Counterexample>,
) -> Option<Object> {
    let p = &program.prog;
    match (decl, broken) {
        (DeclRef::Law(l), Some(Counterexample::Trace(t))) => trace(program, p.law(l), t),
        (DeclRef::Test(t), Some(Counterexample::Args(args))) => test(runner.given(t)?, t, args),
        (DeclRef::Test(t), None) if p.test(t).params.is_empty() => test(runner.given(t)?, t, &[]),
        _ => None,
    }
}

/// What a call answered.
struct Reply {
    ok: bool,
    text: String,
}

impl Reply {
    /// `None` when evaluation stopped for another reason than a refusal.
    fn of(p: &Program, labels: LabelSet, r: &Halted<Value>) -> Option<Reply> {
        match r {
            Ok(v) => Some(Reply { ok: true, text: show_as(p, labels, v) }),
            Err(Halt::Fail(f)) => Some(Reply { ok: false, text: show(p, &Value::Failure(f.clone())) }),
            Err(_) => None,
        }
    }

    fn json(&self) -> Object {
        Object::new().set("ok", self.ok).set("text", &self.text)
    }
}

/// `{call, place, reply?, inside, world, lead?, broke?}`: one step.
struct Shown {
    call: String,
    place: Option<Object>,
    reply: Option<Reply>,
    /// The statements of the rule it called, in the order they ran.
    inside: Vec<Object>,
    world: Json,
    /// It only leads to the start of a trace.
    lead: bool,
    /// The claim was false after it.
    broke: bool,
}

impl Shown {
    fn json(self) -> Object {
        Object::new()
            .set("call", self.call)
            .set("place", self.place)
            .set_opt("reply", self.reply.map(|r| r.json()))
            .set("inside", self.inside)
            .set("world", self.world)
            .set("lead", self.lead)
            .set("broke", self.broke)
    }
}

fn replay(from: &str, start: Json, steps: Vec<Shown>, with: Json, why: Option<Object>) -> Object {
    Object::new()
        .set("from", from)
        .set("start", start)
        .set("steps", arr(steps, Shown::json))
        .set("with", with)
        .set_opt("why", why)
}

fn named(p: &Program, params: &[Param], values: &[(String, Value)]) -> Json {
    let text = |name: &str, v: &Value| match params.iter().find(|x| x.name == name) {
        Some(x) => show_param(p, x, v),
        None => show(p, v),
    };
    arr(values, |(name, v)| Object::new().set("name", name).set("text", text(name, v)))
}

/// The counterexample of a law, from the world it starts in to the step that breaks it.
fn trace(program: &Checked, law: &LawDecl, t: &BrokenTrace) -> Option<Object> {
    let p = &program.prog;
    let mut it = Interp::new(program).ok()?;
    if let Some(w) = &t.start {
        it.world = w.clone();
    }
    let start = world(&it);
    let mut shown = Vec::new();
    let mut seen = Trace::default();
    // What a call causes is not shown yet: a trace that has some is told and not replayed.
    for c in &t.prefix {
        shown.push(event(&mut it, c.call()?, true)?.0);
    }
    seen.states.push(it.world_value(0));
    for (index, c) in (0u32..).zip(t.steps.iter().take(t.broke_at)) {
        let e = c.call()?;
        let before = it.world_value(index);
        let (step, reply) = event(&mut it, e, false)?;
        shown.push(step);
        let after = it.world_value(index + 1);
        seen.steps.push(Value::Step(Rc::new(Step {
            event: Value::Event(e.clone()),
            reply,
            at: it.world.now,
            index,
            before,
            after: after.clone(),
        })));
        seen.states.push(after);
    }
    if let Some(last) = shown.last_mut() {
        last.broke = true;
    }
    let why = explain::why(&mut it, law, seen, &t.others, t.prefix.len());
    let from = if t.start.is_some() { "allowed" } else { "initial" };
    Some(replay(from, start, shown, named(p, &law.params, &t.others), why))
}

/// Run one call of a trace, and give its reply as the law sees it.
fn event(it: &mut Interp<'_>, e: &Event, lead: bool) -> Option<(Shown, Value)> {
    let p = it.prog;
    let args: Vec<Option<Value>> = e.args.iter().cloned().map(Some).collect();
    let rule = e.rule()?;
    let inside = inside(it, rule, args.clone());
    let result = it.call_rule(rule, &[], args);
    let reply = Reply::of(p, it.labels.at(p.rule(rule).info.name_span), &result)?;
    let (tag, v) = match result {
        Ok(v) => (OK_TAG, v),
        Err(Halt::Fail(f)) => (ERR_TAG, Value::Failure(f)),
        Err(_) => return None,
    };
    let shown = Shown {
        call: short(p, e),
        place: place(&p.sources, p.rule(rule).info.name_span),
        reply: Some(reply),
        inside,
        world: world(it),
        lead,
        broke: false,
    };
    Some((shown, Value::Variant(p.result_type, tag, Rc::new(vec![v]))))
}

/// The call as source, without the module when the program has only one.
fn short(p: &Program, e: &Event) -> String {
    let text = call(p, e);
    let own = p.modules.iter().skip(1).filter(|m| m.library.is_none()).count();
    match text.split_once('.') {
        Some((_, rest)) if own == 1 => rest.to_string(),
        _ => text,
    }
}

/// A test from its `@given` world, statement by statement, up to the one that fails.
fn test(mut it: Interp<'_>, t: TestId, args: &[Value]) -> Option<Object> {
    let p = it.prog;
    let test = p.test(t);
    let start = world(&it);
    let with: Vec<(String, Value)> = test.params.iter().map(|x| x.name.to_string()).zip(args.iter().cloned()).collect();
    let mut env = it.bind(&test.info, &test.params, args.iter().cloned().map(Some).collect()).ok()?;
    let mut shown = Vec::new();
    for s in &test.body.stmts {
        let (reply, inside) = called(&it, &env, s);
        let end = it.exec(&mut env, s);
        shown.push(Shown {
            call: p.snippet(s.span).trim_end_matches(';').to_string(),
            place: place(&p.sources, s.span),
            reply,
            inside,
            world: world(&it),
            lead: false,
            broke: end.is_err(),
        });
        if !matches!(end, Ok(Flow::Normal)) {
            break;
        }
    }
    let from = if test.given.is_empty() { "initial" } else { "given" };
    Some(replay(from, start, shown, named(p, &test.params, &with), None))
}

/// The reply of the rule a test statement calls, and what happened inside it:
/// run beside the test, in a copy of its world.
fn called(it: &Interp<'_>, env: &Env, s: &Stmt) -> (Option<Reply>, Vec<Object>) {
    let (StmtKind::Expr(e) | StmtKind::Expect { subject: e, .. } | StmtKind::Let { value: e, .. }) = &s.kind else {
        return (None, Vec::new());
    };
    let ExprKind::Call { callee: Callee::Rule(r), args, .. } = &e.kind else { return (None, Vec::new()) };
    let (mut copy, mut env) = (it.fork(), env.clone());
    let args: Halted<Vec<Option<Value>>> =
        args.iter().map(|a| a.as_ref().map(|a| copy.eval_in(&mut env, a)).transpose()).collect();
    let Ok(args) = args else { return (None, Vec::new()) };
    let inside = inside(&copy, *r, args.clone());
    (Reply::of(it.prog, it.labels.at(e.span), &copy.call_rule(*r, &[], args)), inside)
}

/// `{text, place, bound?, failed?, world}` for each statement of a rule's body,
/// run in a copy of the world, up to one that fails. Empty when a guard refuses the call.
fn inside(it: &Interp<'_>, r: RuleId, args: Vec<Option<Value>>) -> Vec<Object> {
    let p = it.prog;
    let rule = p.rule(r);
    let Some(ExprKind::Block(body)) = rule.body.expr().map(|e| &e.kind) else { return Vec::new() };
    let mut copy = it.fork();
    let Ok(mut env) = copy.bind(&rule.info, &rule.params, args) else { return Vec::new() };
    let mut out = Vec::new();
    if !rule.clauses().all(|(_, g)| matches!(copy.eval_in(&mut env, &g.cond), Ok(Value::Bool(true)))) {
        return out;
    }
    for s in &body.stmts {
        let end = copy.exec(&mut env, s);
        let bound = match &s.kind {
            StmtKind::Let { name, .. } => env.get(*name).map(|v| format!("{name} = {}", copy.told(s.span, v))),
            _ => None,
        };
        let failed = match &end {
            Err(Halt::Fail(f)) => Some(show(p, &Value::Failure(f.clone()))),
            _ => None,
        };
        let line = Object::new()
            .set("text", p.snippet(s.span))
            .set("place", place(&p.sources, s.span))
            .set_opt("bound", bound)
            .set_opt("failed", failed)
            .set("world", world(&copy));
        out.push(line);
        if !matches!(end, Ok(Flow::Normal)) {
            break;
        }
    }
    out
}
