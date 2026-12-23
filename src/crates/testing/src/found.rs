//! A counterexample apart from the run that found it: as JSON, and tried again on a program that may have changed.

use crate::codec::{decode, encode};
use crate::counterexample::{BrokenPair, BrokenTrace, Counterexample};
use crate::plan::Check;
use crate::trace::{Choice, Start, Turn};
use spec_lang_engine::display::is_said;
use spec_lang_engine::{Event, Value, World};
use spec_lang_ir::*;
use spec_lang_wire::{Json, Object};
use std::rc::Rc;

/// What broke a check, and how that was found.
#[derive(Clone, Debug)]
pub struct Found {
    pub case: Counterexample,
    /// The run it is from: `trace 3 of 200, seed 8611 (base seed 0)`.
    pub how: String,
    /// How many calls it had before it was shrunk; 0 for the arguments of a property.
    pub from: usize,
}

/// What happened to the program since a counterexample was found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Since {
    /// Nothing the check could read has changed.
    Nothing,
    Edits,
}

impl Found {
    /// Whether a reader may have all of it. One with a value whose place has a label is written into no file: the check is
    /// run again, and its seed finds the same.
    pub fn is_said(&self, p: &Program, check: Check) -> bool {
        let said = |labels: LabelSet, v: &Value| is_said(p, labels, v);
        let param = |x: &Param, v| said(p.labels_of(&x.labels, &x.ty), v);
        let params: &[Param] = match check {
            Check::Law(l) => &p.law(l).params,
            Check::Property(t) | Check::Test(t) => &p.test(t).params,
            Check::Row(..) => &[],
        };
        let (start, others, calls): (_, _, Vec<&Choice>) = match &self.case {
            Counterexample::Args(args) => return params.iter().zip(args).all(|(x, v)| param(x, v)),
            Counterexample::Trace(t) => (&t.start, &t.others, t.prefix.iter().chain(&t.steps).collect()),
            Counterexample::Pair(t) => {
                let turns = t.turns.iter().flat_map(|t| t.first.iter().chain(&t.second));
                (&t.start, &t.others, t.prefix.iter().chain(turns).collect())
            }
        };
        let mut events = calls.into_iter().filter_map(|c| Some(Value::Event(c.call()?.clone())));
        let mut states = p.states.iter().zip(start.drawn().into_iter().flat_map(|w| &w.states));
        let mut owned = start.drawn().into_iter().flat_map(|w| w.live.iter());
        let mut others = others.iter().filter_map(|(name, v)| Some((params.iter().find(|x| x.name == *name)?, v)));
        events.all(|e| said(LabelSet::NONE, &e))
            && states.all(|(s, v)| said(p.labels_of(&s.info.labels, &s.ty), v))
            && owned.all(|(t, live)| live.iter().all(|v| said(LabelSet::of(&p.ty(*t).info.labels), v)))
            && others.all(|(x, v)| param(x, v))
    }

    /// `None` when it holds a value that has no JSON.
    pub fn json(&self, p: &Program) -> Option<Json> {
        let json = Object::new().set("how", &self.how).set("from", self.from);
        let json = match &self.case {
            Counterexample::Args(args) => json.set("args", all(p, args)?),
            Counterexample::Trace(t) => {
                // Nor has a fault a JSON yet.
                if t.faults.is_some() {
                    return None;
                }
                let json = led(p, json, &t.start, t.seed, &t.prefix)?.set("steps", calls(p, &t.steps)?);
                json.set("with", with(p, &t.others)?).set("brokeAt", t.broke_at)
            }
            Counterexample::Pair(t) => {
                let one = |c: &Option<Choice>| match c {
                    Some(c) => Some(Some(call(p, c)?)),
                    None => Some(None),
                };
                let turn = |t: &Turn| {
                    Some(if t.is_same() {
                        Object::new().set_opt("both", one(&t.first)?).into()
                    } else {
                        Object::new().set_opt("first", one(&t.first)?).set_opt("second", one(&t.second)?).into()
                    })
                };
                let turns = t.turns.iter().map(turn).collect::<Option<Vec<Json>>>()?;
                let json = led(p, json, &t.start, t.seed, &t.prefix)?.set("turns", turns);
                json.set("with", with(p, &t.others)?).set("brokeAt", t.broke_at)
            }
        };
        Some(json.into())
    }

    /// What [`Found::json`] wrote, as values of this program. `None` when it has no such rule, state or value any
    /// more. Whether the values are of the types that are asked for now, a run says.
    pub fn read(p: &Program, check: Check, json: &Json) -> Option<Found> {
        let count = |j: &Json| usize::try_from(j.as_int()?).ok();
        let case = match check {
            _ if check.of_values(p).is_some() => {
                let args = json.get("args")?.as_arr()?.iter().map(|v| decode(p, v));
                Counterexample::Args(args.collect::<Option<_>>()?)
            }
            Check::Law(l) => {
                let start = match json.get("start") {
                    None if json.get("given").is_some() => Start::Given,
                    None => Start::Reached,
                    Some(written) => {
                        let written = written.as_obj()?;
                        let each = states(p).map(|s| decode(p, written.get(&s)?)).collect::<Option<Vec<_>>>()?;
                        (written.iter().count() == each.len()).then_some(Start::Drawn(World::new(each)))?
                    }
                };
                // In the order the law asks for them.
                let with = json.get("with")?.as_obj()?;
                let others = p.law(l).others().map(|q| Some((q.name.to_string(), decode(p, with.get(&q.name)?)?)));
                let others = others.collect::<Option<_>>()?;
                let seed = match json.get("seed") {
                    Some(written) => u64::try_from(written.as_int()?).ok()?,
                    None => 0,
                };
                let choices = |j: &Json| j.as_arr()?.iter().map(|j| choice(p, j)).collect::<Option<Vec<_>>>();
                let (prefix, broke_at) = (choices(json.get("prefix")?)?, count(json.get("brokeAt")?)?);
                if p.law(l).is_of_pairs() {
                    let turns = json.get("turns")?.as_arr()?.iter().map(|j| turn(p, j)).collect::<Option<_>>()?;
                    Counterexample::Pair(BrokenPair { start, seed, prefix, turns, others, broke_at })
                } else {
                    let steps = choices(json.get("steps")?)?;
                    Counterexample::Trace(BrokenTrace { start, seed, faults: None, prefix, steps, others, broke_at })
                }
            }
            Check::Row(..) | Check::Test(_) | Check::Property(_) => return None,
        };
        Some(Found { case, how: json.get("how")?.as_str()?.to_string(), from: count(json.get("from")?)? })
    }
}

fn states(p: &Program) -> impl Iterator<Item = String> {
    p.states.iter().map(|s| p.qualified(&s.info))
}

fn all(p: &Program, vs: &[Value]) -> Option<Vec<Json>> {
    vs.iter().map(|v| encode(p, v)).collect()
}

/// A call as it was made. What a call causes has no JSON yet, so a trace that shows it is looked for again.
fn call(p: &Program, c: &Choice) -> Option<Object> {
    let e = c.call()?;
    let rule = p.qualified(&p.rule(e.rule()?).info);
    Some(Object::new().set("rule", rule).set("args", all(p, &e.args)?))
}

fn calls(p: &Program, choices: &[Choice]) -> Option<Vec<Json>> {
    choices.iter().map(|c| Some(call(p, c)?.into())).collect()
}

/// `json` with where the traces begin and what leads there.
fn led(p: &Program, json: Object, start: &Start, seed: u64, prefix: &[Choice]) -> Option<Object> {
    let json = match start {
        Start::Drawn(w) => {
            let each = states(p).zip(&w.states).map(|(name, v)| Some((name, encode(p, v)?)));
            json.set("start", each.collect::<Option<Object>>()?)
        }
        Start::Reached => json,
        // The program says what it is.
        Start::Given => json.set("given", true),
    };
    // Only a program that draws has a use for it.
    let json = if p.draws() { json.set("seed", seed) } else { json };
    Some(json.set("prefix", calls(p, prefix)?))
}

fn with(p: &Program, others: &[(String, Value)]) -> Option<Object> {
    others.iter().map(|(name, v)| Some((name.clone(), encode(p, v)?))).collect()
}

/// What [`call`] wrote.
fn choice(p: &Program, json: &Json) -> Option<Choice> {
    let name = json.get("rule")?.as_str()?;
    let rule = (0..).map(RuleId).zip(&p.rules).find(|(_, r)| p.qualified(&r.info) == name)?.0;
    let args = json.get("args")?.as_arr()?.iter().map(|v| decode(p, v)).collect::<Option<Vec<_>>>()?;
    Some(Choice::calls(Rc::new(Event::call(rule, args))))
}

fn turn(p: &Program, json: &Json) -> Option<Turn> {
    if let Some(both) = json.get("both") {
        return Some(Turn::both(choice(p, both)?));
    }
    let one = |side: &str| match json.get(side) {
        Some(written) => Some(Some(choice(p, written)?)),
        None => Some(None),
    };
    Some(Turn { first: one("first")?, second: one("second")? })
}
