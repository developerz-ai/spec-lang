//! What is empty as long as something has not begun: no vote in a poll that nobody has opened. Types say neither, so a
//! drawn world has votes and no poll.

use super::Candidate;
use spec_lang_engine::display::{is_said, show_in};
use spec_lang_engine::{Value, World};
use spec_lang_ir::*;

/// `w.votes.size == 0 or w.started` for each state that begins empty beside each that begins as `false`, as `none` or as
/// a variant without data.
pub(super) fn not_before(prog: &Program, module: ModuleId, initial: &World) -> Vec<Candidate> {
    let states = || (0..).map(StateId).zip(&initial.states);
    let empty = states().filter_map(|(s, v)| Some((s, is_empty(prog, v)?))).filter(|(_, is)| *is);
    let marks: Vec<_> = states().filter_map(|(s, v)| Some((s, begun(prog, module, s, v)?))).collect();
    let of_each = |(of, _): (StateId, bool)| {
        let others = marks.iter().filter(move |(mark, _)| *mark != of).cloned();
        others.map(move |(mark, begun)| candidate(prog, (of, mark), begun, initial))
    };
    empty.flat_map(of_each).collect()
}

/// How a law says that a state has left the value it begins with, and that value.
#[derive(Clone)]
struct Begun {
    says: String,
    /// `started`, or `not_open`.
    called: String,
    was: String,
}

fn candidate(prog: &Program, (of, mark): (StateId, StateId), begun: Begun, initial: &World) -> Candidate {
    let [it, by] = [of, mark].map(|s| prog.state(s).info.name.clone());
    let is_empty_there = if matches!(initial.states[of.index()], Value::Variant(..)) {
        format!("w.{it} == none")
    } else {
        format!("w.{it}.size == 0")
    };
    let (was, option) = (initial.states[mark.index()].clone(), prog.option_type);
    Candidate {
        states: vec![of, mark],
        name: format!("{it}_only_once_{}", begun.called),
        why: format!("{it} holds nothing as long as {by} is {}", begun.was),
        body: format!("t.states.all(w => {is_empty_there} or {})", begun.says),
        holds: Box::new(move |w| {
            match (holds_nothing(option, w.states.get(of.index())?)?, w.states.get(mark.index())) {
                (true, _) | (_, None) => None,
                (false, Some(now)) => Some(*now != was),
            }
        }),
    }
}

fn begun(prog: &Program, module: ModuleId, s: StateId, v: &Value) -> Option<Begun> {
    let decl = prog.state(s);
    let name = &decl.info.name;
    let labels = prog.labels_of(&decl.info.labels, &decl.ty);
    let was = show_in(prog, labels, v, module);
    let (says, called) = match v {
        Value::Bool(false) => (format!("w.{name}"), name.to_string()),
        Value::Bool(true) => (format!("not w.{name}"), format!("not_{name}")),
        Value::Variant(_, _, data) if data.is_empty() && is_said(prog, labels, v) => {
            (format!("w.{name} != {was}"), format!("{name}_is_set"))
        }
        _ => return None,
    };
    Some(Begun { says, called, was })
}

fn is_empty(prog: &Program, v: &Value) -> Option<bool> {
    holds_nothing(prog.option_type, v)
}

/// `None` of what is never empty.
fn holds_nothing(option: TypeId, v: &Value) -> Option<bool> {
    match v {
        Value::Map(m) => Some(m.is_empty()),
        Value::Set(xs) => Some(xs.is_empty()),
        Value::List(xs) => Some(xs.is_empty()),
        Value::Variant(t, tag, _) if *t == option => Some(*tag == NONE_TAG),
        _ => None,
    }
}
