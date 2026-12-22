//! A smaller question that tells two programs apart in the same way: fewer calls, a smaller world, smaller arguments.

use super::ask::{Asked, Asks, Call, Case, Duo, ENOUGH};
use super::look::Found;
use spec_lang_engine::{Value, World};
use spec_lang_testing::smaller;
use std::collections::BTreeSet;
use std::rc::Rc;

/// Questions asked while one is made smaller.
const BUDGET: u32 = 2000;

/// The smallest of the same kind that the search comes to. A question the two do not take the same way is no smaller
/// one, whatever it shows.
pub(super) fn smallest(duo: &Duo<'_>, mut found: Found) -> Found {
    let kinds = found.apart.kinds();
    let mut left = BUDGET;
    let until = duo.spent() + ENOUGH;
    let mut goes_on = || {
        left = left.saturating_sub(1);
        left > 0 && duo.spent() < until
    };
    let tells = |case: Case| match duo.ask(&case) {
        Asked::Apart(apart) if apart.kinds() == kinds => Some(Found { case, apart: *apart }),
        _ => None,
    };
    loop {
        let one = steps(duo, &found.case);
        let mut next = one.iter().cloned().take_while(|_| goes_on()).find_map(tells);
        if next.is_none() {
            // A limit and what fills it only get smaller together.
            let two = one.iter().flat_map(|case| steps(duo, case));
            next = two.take_while(|_| goes_on()).find_map(tells);
        }
        match next {
            Some(smaller) => found = smaller,
            None => return found,
        }
    }
}

/// Every question one step smaller, the smallest first.
fn steps(duo: &Duo<'_>, case: &Case) -> Vec<Case> {
    let mut out = Vec::new();
    out.extend(fewer(&case.before).into_iter().map(|before| Case { before, ..case.clone() }));
    if let Asks::Law { law, calls, others } = &case.asks {
        let asks = |calls| Asks::Law { law: *law, calls, others: others.clone() };
        out.extend(fewer(calls).into_iter().map(|calls| Case { asks: asks(calls), ..case.clone() }));
    }
    if let Some(world) = &case.world {
        // The initial one needs no words at all, nor does a state that is as it is at the beginning.
        out.push(Case { world: None, ..case.clone() });
        let initial = duo.interp(case.side).map(|it| it.world.states).unwrap_or_default();
        for (i, v) in world.states.iter().enumerate() {
            let Some(at_first) = initial.get(i).filter(|x| *x != v) else { continue };
            out.extend(std::iter::once(at_first.clone()).chain(less(v)).map(|v| {
                let mut world = world.clone();
                world.states[i] = v;
                Case { world: Some(world), ..case.clone() }
            }));
        }
    }
    match &case.asks {
        Asks::Call(call) => {
            let args = one_less(&call.args).into_iter();
            out.extend(args.map(|args| Case { asks: Asks::Call(Call { args, ..call.clone() }), ..case.clone() }));
        }
        Asks::Law { law, calls, others } => {
            for (i, call) in calls.iter().enumerate() {
                out.extend(one_less(&call.args).into_iter().map(|args| {
                    let mut calls = calls.clone();
                    calls[i].args = args;
                    Case { asks: Asks::Law { law: *law, calls, others: others.clone() }, ..case.clone() }
                }));
            }
            out.extend(
                one_less(others)
                    .into_iter()
                    .map(|others| Case { asks: Asks::Law { law: *law, calls: calls.clone(), others }, ..case.clone() }),
            );
        }
    }
    for (i, call) in case.before.iter().enumerate() {
        out.extend(one_less(&call.args).into_iter().map(|args| {
            let mut before = case.before.clone();
            before[i].args = args;
            Case { before, ..case.clone() }
        }));
    }
    out.extend(all_less(case));
    out
}

/// The list without some of its items: without half of them, a quarter, down to one.
fn fewer<T: Clone>(all: &[T]) -> Vec<Vec<T>> {
    let mut out = Vec::new();
    let mut size = all.len();
    while size > 0 {
        let starts = (0..all.len()).step_by(size);
        out.extend(starts.map(|at| [&all[..at], &all[(at + size).min(all.len())..]].concat()));
        size /= 2;
    }
    out
}

/// The arguments with one of them smaller.
fn one_less(all: &[Option<Value>]) -> Vec<Vec<Option<Value>>> {
    let at = |(i, v): (usize, &Option<Value>)| {
        v.iter()
            .flat_map(less)
            .map(move |v| {
                let mut all = all.to_vec();
                all[i] = Some(v);
                all
            })
            .collect::<Vec<_>>()
    };
    all.iter().enumerate().flat_map(at).collect()
}

/// The case with a number or a text of its arguments smaller wherever it stands: what one call puts under a number
/// another finds under the same one.
fn all_less(case: &Case) -> Vec<Case> {
    let of = |asks: &Asks| match asks {
        Asks::Call(call) => call.args.clone(),
        Asks::Law { calls, others, .. } => calls.iter().flat_map(|c| &c.args).chain(others).cloned().collect(),
    };
    let args = case.before.iter().flat_map(|c| c.args.clone()).chain(of(&case.asks)).flatten();
    let simple: BTreeSet<Value> = args.filter(|v| matches!(v, Value::Int(_) | Value::Text(_))).collect();
    let mut out = Vec::new();
    for from in simple {
        for to in less(&from) {
            let args = |all: &[Option<Value>]| {
                all.iter().map(|v| v.as_ref().map(|v| instead(v, &from, &to))).collect::<Vec<_>>()
            };
            let calls =
                |all: &[Call]| all.iter().map(|c| Call { args: args(&c.args), ..c.clone() }).collect::<Vec<_>>();
            let asks = match &case.asks {
                Asks::Call(call) => Asks::Call(Call { args: args(&call.args), ..call.clone() }),
                Asks::Law { law, calls: c, others } => Asks::Law { law: *law, calls: calls(c), others: args(others) },
            };
            let world =
                case.world.as_ref().map(|w| World::new(w.states.iter().map(|v| instead(v, &from, &to)).collect()));
            out.push(Case { side: case.side, world, before: calls(&case.before), asks });
        }
    }
    out
}

/// `v` with `to` wherever it holds `from`.
fn instead(v: &Value, from: &Value, to: &Value) -> Value {
    let all = |xs: &[Value]| Rc::new(xs.iter().map(|x| instead(x, from, to)).collect::<Vec<_>>());
    match v {
        v if v == from => to.clone(),
        Value::List(xs) => Value::List(all(xs)),
        Value::Tuple(xs) => Value::Tuple(all(xs)),
        Value::Record(t, xs) => Value::Record(*t, all(xs)),
        Value::Variant(t, tag, xs) => Value::Variant(*t, *tag, all(xs)),
        Value::Set(xs) => Value::Set(Rc::new(xs.iter().map(|x| instead(x, from, to)).collect())),
        Value::Map(m) => {
            Value::Map(Rc::new(m.iter().map(|(k, x)| (instead(k, from, to), instead(x, from, to))).collect()))
        }
        v => v.clone(),
    }
}

/// Smaller values, the smallest first. A number comes nearer to where the two stop differing by half of the way at a
/// time, one step last, so the last of them is right beside it.
pub(super) fn less(v: &Value) -> Vec<Value> {
    let Value::Int(n) = v else { return smaller(v) };
    let nearer = std::iter::successors(Some(n / 2), |far| Some(far / 2)).take_while(|far| *far != 0).map(|far| n - far);
    let all = [0, 1, n.saturating_neg()].into_iter().chain(nearer);
    all.filter(|x| x.unsigned_abs() < n.unsigned_abs() || (*n < 0 && *x == n.saturating_neg()))
        .map(Value::Int)
        .collect()
}

/// The smallest value that `tells` something, down from one that does.
pub(super) fn smallest_value(v: Value, tells: impl Fn(&Value) -> bool) -> Value {
    let (mut best, mut budget) = (v, BUDGET);
    while let Some(v) = less(&best).into_iter().take_while(|_| spend(&mut budget)).find(&tells) {
        best = v;
    }
    best
}

/// Whether there was something left.
fn spend(budget: &mut u32) -> bool {
    let left = *budget > 0;
    *budget = budget.saturating_sub(1);
    left
}
