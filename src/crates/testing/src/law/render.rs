//! A counterexample as text: the step it broke at, and what that step changed.

use super::runs::Runs;
use super::verdict::{Break, How};
use super::{Law, Others, paste};
use crate::scenario::Ctx;
use crate::trace::{Beside, Choice, Next, Pair, Part, TraceRun};
use spec_lang_diag::contract::{Counterexample, Reached, Start};
use spec_lang_diag::{Diag, Severity};
use spec_lang_engine::display::{call, made, show};
use spec_lang_engine::machine::clock::{Tie, Waits};
use spec_lang_engine::machine::faults::{Fate, Wrong};
use spec_lang_engine::{Event, Tail, Value, World};
use spec_lang_ir::*;
use std::rc::Rc;

/// A step as a test writes it: `call;`, `call -> v;` or `call -> fail E;`.
pub(super) fn step_line(call: &str, reply: &Value, show: impl Fn(&Value) -> String) -> String {
    let inner = match reply {
        Value::Variant(_, _, xs) => xs.first().cloned().unwrap_or(Value::Unit),
        other => other.clone(),
    };
    match inner {
        Value::Unit => format!("{call};"),
        v => format!("{call} -> {};", show(&v)),
    }
}

/// What a choice looks like: a call as a test makes it, and in a comment what a test does not decide.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Shown {
    pub(super) lines: Vec<String>,
    /// At which of them each of its steps stands.
    at: Vec<usize>,
}

/// Each choice of a part. `step` writes one step, behind what is not empty when no call of the test makes it.
fn choices(
    prog: &Program,
    part: &Part,
    steps: &[(Rc<Event>, Value)],
    step: impl Fn(&str, &Event, &Value) -> String,
) -> Vec<Shown> {
    let shown = |(choice, made, beside): (&Choice, std::ops::Range<usize>, &Beside)| {
        let (mut lines, mut at) = (Vec::new(), Vec::new());
        let what = match &choice.next {
            Next::Call(_) | Next::Crash => "",
            Next::Ready(_) | Next::Advance(_) => "// then runs ",
            Next::Again(_) => "// once more runs ",
            Next::Due(_) => "// falls due ",
        };
        if beside.by != 0 {
            lines.push(format!("clock.advance({});", show(prog, &Value::Time(beside.by))));
        }
        lines.extend(beside.drew.map(|from| format!("random.seed({from});")));
        lines.extend(beside.ties.iter().map(|tie| together(prog, tie)));
        lines.extend(beside.wrong.iter().map(went_wrong));
        let made = steps.get(made).unwrap_or_default();
        if let Next::Call(e) = &choice.next
            && e.rule().is_some_and(|r| prog.rule(r).kind == RuleKind::Task)
        {
            // What a test starts gives nothing. A refusal is a step, and so is a reply that was kept.
            at.extend(made.iter().map(|_| lines.len()));
            let refused = made.iter().find(|(_, r)| matches!(r, Value::Variant(_, ERR_TAG, _)));
            lines.push(step(what, e, refused.map_or(&Value::Unit, |(_, r)| r)));
            return Shown { lines, at };
        }
        for (e, r) in made {
            at.push(lines.len());
            lines.push(if matches!(choice.next, Next::Crash) { "crash();".to_string() } else { step(what, e, r) });
        }
        Shown { lines, at }
    };
    part.turns().map(shown).collect()
}

/// The lines of a part, and at which of them each of its steps stands.
pub(super) fn lines(
    prog: &Program,
    part: &Part,
    steps: &[(Rc<Event>, Value)],
    step: impl Fn(&str, &Event, &Value) -> String,
) -> (Vec<String>, Vec<usize>) {
    let (mut lines, mut at) = (Vec::new(), Vec::new());
    for shown in choices(prog, part, steps, step) {
        at.extend(shown.at.iter().map(|line| lines.len() + line));
        lines.extend(shown.lines);
    }
    (lines, at)
}

/// Two runs side by side, each line behind the names of the traces that have it: one line where both made a call and got
/// the same reply.
fn side_by_side(
    prog: &Program,
    [a, b]: [&str; 2],
    pair: &Pair,
    step: impl Fn(&str, &Event, &Value) -> String,
) -> Vec<String> {
    let of = |run: &TraceRun| choices(prog, &run.after, &run.steps, &step);
    let shown = [of(&pair.first), of(&pair.second)];
    let mut lines = Vec::new();
    for (from, to) in pair.ends().zip(pair.ends().skip(1)) {
        let [first, second] = [0, 1].map(|side| -> Vec<&String> {
            let made = shown[side].get(from[side].choices..to[side].choices).unwrap_or_default();
            made.iter().flat_map(|c| &c.lines).collect()
        });
        let named = |names: &str, of: Vec<&String>| of.iter().map(|l| format!("{names}: {l}")).collect::<Vec<_>>();
        if first == second {
            lines.extend(named(&format!("{a}, {b}"), first));
        } else {
            lines.extend(named(a, first).into_iter().chain(named(b, second)));
        }
    }
    lines
}

/// A test runs what falls due together as it stands in the source; the trace had another order, or a call in between.
fn together(prog: &Program, tie: &Tie) -> String {
    let name = |what: &Waits| match what {
        Waits::Timer(rule, _) => format!("`{}`", prog.rule(*rule).info.name),
        Waits::Run(run) => format!("`{}`", prog.rule(run.task).info.name),
        Waits::Deadline(place, _) => {
            let key: Vec<String> = place.path.iter().map(|k| show(prog, k)).collect();
            let name = prog.name_of_stand(place.stand).unwrap_or_default();
            if key.is_empty() { format!("`{name}`") } else { format!("`{name}` of {}", key.join(", ")) }
        }
    };
    let others: Vec<String> = tie.others.iter().map(name).collect();
    let at = show(prog, &Value::Time(tie.at));
    format!("// due together at {at}: {} first, then {}", name(&tie.first), others.join(" and "))
}

fn went_wrong(Wrong { call, fate }: &Wrong) -> String {
    match fate {
        Fate::RequestLost => format!("// `{call}` is lost on its way there"),
        Fate::ReplyLost => format!("// the reply to `{call}` is lost"),
        Fate::CutOff => format!("// the process stops in `{call}`, which has arrived"),
        Fate::Twice => format!("// `{call}` arrives twice"),
        Fate::Answered => format!("// `{call}` is answered"),
    }
}

fn calls(n: usize) -> String {
    format!("{n} {}", if n == 1 { "call" } else { "calls" })
}

/// What breaks the law, with the runs that show it. They end where the law breaks; they had `from` calls when they were
/// found.
pub(super) fn counterexample(
    ctx: &Ctx<'_>,
    law: &Law<'_>,
    runs: &Runs,
    others: &Others,
    broke: &Break,
    from: usize,
) -> Diag {
    let (prog, name, run) = (ctx.prog, &law.decl.info.name, runs.first());
    let states = |w: &World| -> Vec<(String, String)> {
        prog.states.iter().zip(&w.states).map(|(s, v)| (prog.qualified(&s.info), show(prog, v))).collect()
    };
    let step = |what: &str, e: &Event, r: &Value| {
        let call = if what.is_empty() { made(prog, e) } else { call(prog, e) };
        format!("{what}{}", step_line(&call, r, |v| show(prog, v)))
    };
    let (prefix, _) = lines(prog, &run.before, &run.prefix, step);
    // The line of the step it broke at, counted from 1; 0 is the start.
    let (trace, broke_at) = match runs {
        Runs::One(run) => {
            let (trace, stands) = lines(prog, &run.after, &run.steps, step);
            let at = broke.at.checked_sub(1).and_then(|i| stands.get(i)).map_or(0, |line| line + 1);
            (trace, at)
        }
        Runs::Two(pair) => {
            let trace = side_by_side(prog, law.names(), pair, step);
            let at = if broke.at == 0 { 0 } else { trace.len() };
            (trace, at)
        }
    };
    let size = runs.size();
    let from_where = if run.start.is_some() { "from a random lawful world" } else { "from a reached world" };
    let found = match runs {
        Runs::One(_) => format!("after {} {from_where}", calls(size)),
        Runs::Two(pair) => {
            let [a, b] = [&pair.first, &pair.second].map(|run| calls(run.steps.len()));
            format!("of two traces, one of {a} and one of {b}, {from_where}")
        }
    };
    let mut d = match &broke.how {
        How::False => {
            let what = format!("law {name} is false {found}");
            Diag::new(Severity::Failure, "F-LAW", what).with_span(law.decl.body.span)
        }
        How::Stopped(d) => d.clone().with_note(format!("law {name} has no answer {found}")),
    };
    if run.start.is_some() {
        d = d.with_note(
            "nobody searched for calls that reach the start world: a missing state law is as likely as a bug",
        );
    }
    let changed = match (runs, run.steps.last(), &run.worlds[..]) {
        (Runs::One(_), Some(_), [.., before, after]) => diff(prog, before, after),
        _ => Vec::new(),
    };
    if law.moves.ahead.is_some() && matches!(broke.how, How::False) {
        d = d.with_note(after(prog, &run.tail));
    }
    if let Runs::Two(pair) = runs
        && let (Some(first), Some(second)) = (pair.first.worlds.last(), pair.second.worlds.last())
    {
        let ([a, b], apart) = (law.names(), diff(prog, first, second));
        if !apart.is_empty() {
            d = d.with_note(format!("at the end, from `{a}` to `{b}`: {}", apart.join("; ")));
        }
    }
    d.counterexample = Some(Counterexample {
        replay: None,
        start: Start {
            world: run.worlds.first().map(states).unwrap_or_default(),
            reached: if run.start.is_some() { Reached::NotSearched } else { Reached::By(prefix) },
        },
        trace,
        broke_at,
        changed,
        with: others.iter().map(|(k, v)| (k.clone(), show(prog, v))).collect(),
        shrunk: (from, size),
        test: paste::tests(ctx, law, runs, others),
    });
    match (broke.at, &broke.how, &run.start) {
        (0, How::False, Some(_)) => {
            d.with_note("only a law that is `t.states.all(..)` itself is assumed of a start world")
        }
        _ => d,
    }
}

/// What came after the trace, for whoever wonders why it is too late.
fn after(prog: &Program, tail: &Tail) -> String {
    let time = |t: i128| show(prog, &Value::Time(t));
    let made = match tail.worlds.last() {
        None => "nothing happens".to_string(),
        Some(last) => format!("{} more, the last at {}", tail.worlds.len(), time(last.world.now)),
    };
    let end = if tail.rest { "and nothing changes any more".to_string() } else { format!("before {}", time(tail.end)) };
    format!("after the trace, when nobody calls and nothing goes wrong: {made}, {end}")
}

/// The state entries a step changed: `board.tasks[2]: absent -> Task(...)`.
fn diff(prog: &Program, before: &World, after: &World) -> Vec<String> {
    changes(before, after, prog, |s| prog.qualified(&s.info))
}

/// The entries of the states that are not the same in two worlds, each state called what `name` calls it.
pub(crate) fn changes(
    before: &World,
    after: &World,
    prog: &Program,
    name: impl Fn(&StateDecl) -> String,
) -> Vec<String> {
    let states = prog.states.iter().zip(before.states.iter().zip(&after.states));
    states.flat_map(|(s, (b, a))| if b == a { Vec::new() } else { changed(prog, &name(s), b, a) }).collect()
}

/// What is not the same in two values of one place: each entry of a map, or the whole.
pub(crate) fn changed(prog: &Program, name: &str, before: &Value, after: &Value) -> Vec<String> {
    let (Value::Map(b), Value::Map(a)) = (before, after) else {
        return vec![format!("{name}: {} -> {}", show(prog, before), show(prog, after))];
    };
    let entry = |v: Option<&Value>| v.map_or("absent".to_string(), |v| show(prog, v));
    let keys: std::collections::BTreeSet<&Value> = b.keys().chain(a.keys()).collect();
    let differ = keys.into_iter().map(|k| (k, b.get(k), a.get(k))).filter(|(_, x, y)| x != y);
    differ.map(|(k, x, y)| format!("{name}[{}]: {} -> {}", show(prog, k), entry(x), entry(y))).collect()
}
