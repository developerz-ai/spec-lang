//! A run that breaks a law as given, when and then: every value as it was, and what each step changed.

use super::english::{English, words};
use super::{Line, Word};
use spec_lang_engine::display::{show, show_as, show_state};
use spec_lang_engine::{Value, World};
use spec_lang_ir::*;
use spec_lang_testing::{Counterexample, Retold, RetoldStep};
use spec_lang_types::Checked;
use spec_lang_view::sequence::{Trace, TraceReply, TraceStep, trace_sequence};
use std::collections::BTreeSet;

struct Told {
    lines: Vec<Line>,
    trace: Trace,
}

/// The runs that break `law` line by line, and a diagram of one. Two begin alike, so the second is told from there.
pub(super) fn lines(
    program: &Checked,
    law: LawId,
    runs: &[Retold],
    case: &Counterexample,
) -> (Vec<Line>, Option<String>) {
    let others = match case {
        Counterexample::Args(_) => &[][..],
        Counterexample::Trace(t) => &t.others,
        Counterexample::Pair(t) => &t.others,
    };
    let mut told = runs.iter().map(|run| told(program, law, run, others));
    let Some(Told { mut lines, trace }) = told.next() else { return (Vec::new(), None) };
    let Some(second) = told.next() else { return (lines, Some(trace_sequence(&trace).to_mermaid())) };
    lines.push(Line { depth: 0, word: Word::Given, text: "the same beginning a second time".into(), step: None });
    lines.extend(second.lines.into_iter().filter(|line| matches!(line.word, Word::When | Word::Then)));
    (lines, None)
}

/// What a trace that starts at a drawn world finds as every program begins goes without saying.
fn told(program: &Checked, law: LawId, run: &Retold, others: &[(String, Value)]) -> Told {
    let p = &program.prog;
    let e = English::of(program);
    let info = &p.law(law).info;
    let mut lines = Vec::new();
    let mut say = |word, text: String| lines.push(Line { depth: 0, word, text, step: None });
    for step in &run.before {
        if step.passed != 0 {
            say(Word::Given, e.passed(step.passed));
        }
        say(Word::Given, e.event(&step.event));
    }
    let start = run.worlds.first();
    let given: Vec<(StateId, &Value)> = states(p)
        .zip(start.into_iter().flat_map(|w| &w.states))
        .filter(|(s, v)| run.before.is_empty() && run.initial.states.get(s.index()) != Some(*v))
        .collect();
    for (s, v) in &given {
        let labels = labels(p, *s);
        match v {
            v if !labels.is_empty() => {
                say(Word::Given, format!("{} is {}", words(&p.state(*s).info.name), e.value_as(labels, v)));
            }
            Value::Map(entries) if !entries.is_empty() => {
                let item = p.state(*s).ty.item();
                entries.iter().for_each(|(k, v)| say(Word::Given, e.is_now(&e.entry_of(*s, k), "is", item, v)));
            }
            v => say(Word::Given, e.is_now(&words(&p.state(*s).info.name), "is", Some(&p.state(*s).ty), v)),
        }
    }
    for (name, v) in others {
        let param = p.law(law).params.iter().find(|x| x.name == *name);
        let value = param.map_or_else(|| e.value(v), |x| e.given_to(x, v));
        say(Word::Where, format!("{} is {value}", words(name)));
    }
    let mut steps = Vec::new();
    for (step, world) in run.steps.iter().zip(run.worlds.windows(2)) {
        if step.passed != 0 {
            say(Word::When, e.passed(step.passed));
        }
        say(Word::When, if step.caused { e.by_itself(&step.event) } else { e.event(&step.event) });
        let mut then = Vec::new();
        match reply(&step.reply) {
            Value::Unit => {}
            Value::Failure(f) => then.push(e.failure(f)),
            v => then.push(format!("it gives {}", e.value_as(replied(program, step), v))),
        }
        let changes = changes(e, &world[0], &world[1]);
        if then.is_empty() && changes.is_empty() {
            then.push("nothing changes".into());
        }
        then.into_iter().chain(changes).for_each(|text| say(Word::Then, text));
        steps.push(drawn(program, step, &world[0], &world[1]));
    }
    let qualified = |(s, v): &(StateId, &Value)| (p.state(*s).info.name.clone(), show_state(p, p.state(*s), v));
    let trace = Trace {
        title: p.qualified(info),
        actor: "trace".into(),
        given: given.iter().map(qualified).collect(),
        steps,
        verdict: Some(format!("{} is false here", info.name)),
    };
    Told { lines, trace }
}

fn states(p: &Program) -> impl Iterator<Item = StateId> {
    (0..p.states.len()).filter_map(|i| u32::try_from(i).ok()).map(StateId)
}

fn labels(p: &Program, s: StateId) -> LabelSet {
    let state = p.state(s);
    p.labels_of(&state.info.labels, &state.ty)
}

/// The labels of what the rule of a step replies.
fn replied(program: &Checked, step: &RetoldStep) -> LabelSet {
    let name = step.event.rule().map(|r| program.prog.rule(r).info.name_span);
    name.map_or(LabelSet::NONE, |at| program.labels.at(at))
}

/// What a step gave: the value, or the failure.
fn reply(reply: &Value) -> &Value {
    match reply {
        Value::Variant(_, _, xs) => xs.first().unwrap_or(&Value::Unit),
        v => v,
    }
}

/// What is another in the second world: of maps the entries.
fn changes(e: English<'_>, before: &World, after: &World) -> Vec<String> {
    let mut out = Vec::new();
    for (s, (a, b)) in states(e.p).zip(before.states.iter().zip(&after.states)).filter(|(_, (a, b))| a != b) {
        let StateDecl { info, ty, .. } = e.p.state(s);
        let name = words(&info.name);
        if !labels(e.p, s).is_empty() {
            out.push(format!("{name} is now another"));
        } else if let (Value::Map(a), Value::Map(b)) = (a, b) {
            for (k, v) in b.iter().filter(|(k, v)| a.get(k) != Some(v)) {
                out.push(e.is_now(&e.entry_of(s, k), "is now", ty.item(), v));
            }
            out.extend(a.keys().filter(|k| !b.contains_key(k)).map(|k| format!("{} is gone", e.entry_of(s, k))));
        } else {
            let [a, b] = [a, b].map(|v| e.typed(Some(ty), v));
            out.push(format!("{name} is now {b}, it was {a}"));
        }
    }
    out
}

/// The step as the diagram draws it, its values as source.
fn drawn(program: &Checked, step: &RetoldStep, before: &World, after: &World) -> TraceStep {
    let p = &program.prog;
    let rule = step.event.rule().map(|r| p.rule(r));
    let module = rule.map(|r| p.module(r.info.module).name.clone()).unwrap_or_default();
    let call = spec_lang_engine::display::call(p, &step.event);
    let of = |v: Option<&Value>| v.map_or("nothing".to_string(), |v| show(p, v));
    let mut writes = Vec::new();
    for (s, (a, b)) in states(p).zip(before.states.iter().zip(&after.states)).filter(|(_, (a, b))| a != b) {
        let mut change = |text: String| writes.push((p.state(s).info.name.clone(), text));
        if !labels(p, s).is_empty() {
            change("changed".to_string());
        } else if let (Value::Map(a), Value::Map(b)) = (a, b) {
            let keys: BTreeSet<&Value> = a.keys().chain(b.keys()).filter(|k| a.get(k) != b.get(k)).collect();
            keys.into_iter().for_each(|k| change(format!("{}: {} -> {}", show(p, k), of(a.get(k)), of(b.get(k)))));
        } else {
            change(format!("{} -> {}", show(p, a), show(p, b)));
        }
    }
    TraceStep {
        module,
        call: call.split_once('.').map_or(call.clone(), |(_, call)| call.to_string()),
        reply: match reply(&step.reply) {
            Value::Unit => TraceReply::Ok,
            Value::Failure(f) => TraceReply::Fail(f.name.clone()),
            v => TraceReply::Value(show_as(p, replied(program, step), v)),
        },
        reads: Vec::new(),
        writes,
        out: Vec::new(),
    }
}
