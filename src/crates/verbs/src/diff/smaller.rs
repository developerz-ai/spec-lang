//! A smaller question that tells two programs apart in the same way: fewer calls, a smaller world, smaller arguments.

use super::ask::{Asked, Asks, Call, Case, Duo, ENOUGH};
use super::look::Found;
use crate::less::{instead, is_simple, less};
use crate::numbers::{of_steps, steps as steps_of};
use spec_lang_engine::{Value, World};
use spec_lang_testing::Sampler;
use std::collections::BTreeSet;
use std::mem::discriminant;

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
    // Its values are of the program that it is a question to.
    let by = &duo.samplers[case.side.i()];
    let mut out = Vec::new();
    out.extend(fewer(&case.given).into_iter().map(|given| Case { given, ..case.clone() }));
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
            out.extend(std::iter::once(at_first.clone()).chain(less(by, v)).map(|v| {
                let mut world = world.clone();
                world.states[i] = v;
                Case { world: Some(world), ..case.clone() }
            }));
        }
    }
    out.extend(both_less(case));
    match &case.asks {
        Asks::Call(call) => {
            let args = one_less(by, &call.args).into_iter();
            out.extend(args.map(|args| Case { asks: Asks::Call(Call { args, ..call.clone() }), ..case.clone() }));
        }
        Asks::Law { law, calls, others } => {
            for (i, call) in calls.iter().enumerate() {
                out.extend(one_less(by, &call.args).into_iter().map(|args| {
                    let mut calls = calls.clone();
                    calls[i].args = args;
                    Case { asks: Asks::Law { law: *law, calls, others: others.clone() }, ..case.clone() }
                }));
            }
            out.extend(
                one_less(by, others)
                    .into_iter()
                    .map(|others| Case { asks: Asks::Law { law: *law, calls: calls.clone(), others }, ..case.clone() }),
            );
        }
    }
    for now in less(by, &Value::Time(case.now)) {
        if let Value::Time(now) = now {
            out.push(Case { now, ..case.clone() });
        }
    }
    for before in one_call_less(by, &case.before) {
        out.push(Case { before, ..case.clone() });
    }
    for given in one_call_less(by, &case.given) {
        out.push(Case { given, ..case.clone() });
    }
    out.extend(all_less(by, case));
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

/// The calls with one argument of one of them smaller.
fn one_call_less(by: &Sampler<'_>, all: &[Call]) -> Vec<Vec<Call>> {
    let at = |(i, call): (usize, &Call)| {
        let less = one_less(by, &call.args).into_iter().map(move |args| {
            let mut all = all.to_vec();
            all[i].args = args;
            all
        });
        less.collect::<Vec<_>>()
    };
    all.iter().enumerate().flat_map(at).collect()
}

/// The arguments with one of them smaller.
fn one_less(by: &Sampler<'_>, all: &[Option<Value>]) -> Vec<Vec<Option<Value>>> {
    let at = |(i, v): (usize, &Option<Value>)| {
        v.iter()
            .flat_map(|v| less(by, v))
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
fn all_less(by: &Sampler<'_>, case: &Case) -> Vec<Case> {
    let simple = simple_of(case);
    simple.iter().flat_map(|from| less(by, from).into_iter().map(|to| everywhere(case, from, &to))).collect()
}

/// The case with two of its numbers smaller by the same, one of them asked about. Where only their distance counts, a day
/// and today, each alone comes down no further than that gives way.
fn both_less(case: &Case) -> Vec<Case> {
    let (Asks::Call(Call { args: asked, .. }) | Asks::Law { others: asked, .. }) = &case.asks;
    let is_asked = |v: &Value| asked.iter().flatten().any(|x| x == v);
    let numbers: Vec<(Value, i128)> =
        simple_of(case).into_iter().filter_map(|v| Some((v.clone(), steps_of(&v)?))).collect();
    let mut out = Vec::new();
    for (small, n) in numbers.iter().filter(|(_, n)| *n > 0) {
        let greater = |(v, m): &&(Value, i128)| m > n && discriminant(v) == discriminant(small);
        for (great, m) in numbers.iter().filter(greater).filter(|(v, _)| is_asked(v) || is_asked(small)) {
            for to in (0..2).filter(|to| to < n) {
                let (Some(less), Some(lesser)) = (of_steps(small, to), of_steps(great, m - (n - to))) else { continue };
                // The greater one is nowhere among what the smaller one became.
                out.push(everywhere(&everywhere(case, small, &less), great, &lesser));
            }
        }
    }
    out
}

/// The numbers and texts that are arguments of the case.
fn simple_of(case: &Case) -> BTreeSet<Value> {
    let of = |asks: &Asks| match asks {
        Asks::Call(call) => call.args.clone(),
        Asks::Law { calls, others, .. } => calls.iter().flat_map(|c| &c.args).chain(others).cloned().collect(),
    };
    let args = case.given.iter().chain(&case.before).flat_map(|c| c.args.clone()).chain(of(&case.asks)).flatten();
    args.filter(is_simple).collect()
}

/// The case with `to` wherever it has `from`.
fn everywhere(case: &Case, from: &Value, to: &Value) -> Case {
    let args = |all: &[Option<Value>]| all.iter().map(|v| v.as_ref().map(|v| instead(v, from, to))).collect::<Vec<_>>();
    let calls = |all: &[Call]| all.iter().map(|c| Call { args: args(&c.args), ..c.clone() }).collect::<Vec<_>>();
    let asks = match &case.asks {
        Asks::Call(call) => Asks::Call(Call { args: args(&call.args), ..call.clone() }),
        Asks::Law { law, calls: c, others } => Asks::Law { law: *law, calls: calls(c), others: args(others) },
    };
    let world = case.world.as_ref().map(|w| World::new(w.states.iter().map(|v| instead(v, from, to)).collect()));
    let (given, before) = (calls(&case.given), calls(&case.before));
    Case { side: case.side, given, world, before, now: case.now, asks }
}

/// The smallest value that `tells` something, down from one that does.
pub(super) fn smallest_value(by: &Sampler<'_>, v: Value, tells: impl Fn(&Value) -> bool) -> Value {
    let (mut best, mut budget) = (v, BUDGET);
    while let Some(v) = less(by, &best).into_iter().take_while(|_| spend(&mut budget)).find(&tells) {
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
