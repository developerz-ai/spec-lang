//! A counterexample apart from the run that found it: as JSON, and tried again on a program that may have changed.

use crate::codec::{decode, encode};
use crate::counterexample::{BrokenTrace, Counterexample};
use crate::plan::Check;
use crate::trace::Choice;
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
    /// `None` when it holds a value that has no JSON.
    pub fn json(&self, p: &Program) -> Option<Json> {
        let json = Object::new().set("how", &self.how).set("from", self.from);
        let all = |vs: &[Value]| vs.iter().map(|v| encode(p, v)).collect::<Option<Vec<Json>>>();
        let json = match &self.case {
            Counterexample::Args(args) => json.set("args", all(args)?),
            Counterexample::Trace(t) => {
                // What a call causes has no JSON yet, nor has a fault, so a trace that shows one is looked for again.
                if t.faults.is_some() {
                    return None;
                }
                let calls = |es: &[Choice]| {
                    let call = |c: &Choice| {
                        let e = c.call()?;
                        let rule = p.qualified(&p.rule(e.rule()?).info);
                        Some(Object::new().set("rule", rule).set("args", all(&e.args)?).into())
                    };
                    es.iter().map(call).collect::<Option<Vec<Json>>>()
                };
                let named = |vs: &mut dyn Iterator<Item = (String, &Value)>| {
                    vs.map(|(name, v)| Some((name, encode(p, v)?))).collect::<Option<Object>>()
                };
                let json = match &t.start {
                    Some(w) => json.set("start", named(&mut states(p).zip(&w.states))?),
                    None => json,
                };
                // Only a program that draws has a use for it.
                let json = if p.draws() { json.set("seed", t.seed) } else { json };
                json.set("prefix", calls(&t.prefix)?)
                    .set("steps", calls(&t.steps)?)
                    .set("with", named(&mut t.others.iter().map(|(name, v)| (name.clone(), v)))?)
                    .set("brokeAt", t.broke_at)
            }
        };
        Some(json.into())
    }

    /// What [`Found::json`] wrote, as values of this program. `None` when it has no such rule, state or value any
    /// more. Whether the values are of the types that are asked for now, a run says.
    pub fn read(p: &Program, check: Check, json: &Json) -> Option<Found> {
        let all = |j: &Json| j.as_arr()?.iter().map(|v| decode(p, v)).collect::<Option<Vec<_>>>();
        let count = |j: &Json| usize::try_from(j.as_int()?).ok();
        let case = match check {
            _ if check.of_values(p).is_some() => Counterexample::Args(all(json.get("args")?)?),
            Check::Law(l) => {
                let call = |j: &Json| {
                    let name = j.get("rule")?.as_str()?;
                    let rule = (0..).map(RuleId).zip(&p.rules).find(|(_, r)| p.qualified(&r.info) == name)?.0;
                    Some(Choice::calls(Rc::new(Event::call(rule, all(j.get("args")?)?))))
                };
                let calls = |j: &Json| j.as_arr()?.iter().map(call).collect::<Option<Vec<_>>>();
                let start = match json.get("start") {
                    Some(written) => {
                        let written = written.as_obj()?;
                        let each = states(p).map(|s| decode(p, written.get(&s)?)).collect::<Option<Vec<_>>>()?;
                        (written.iter().count() == each.len()).then_some(Some(World::new(each)))?
                    }
                    None => None,
                };
                // In the order the law asks for them.
                let (traced, _) = p.law(l).trace()?;
                let with = json.get("with")?.as_obj()?;
                let params = p.law(l).params.iter().enumerate().filter(|(i, _)| *i != traced);
                let others = params.map(|(_, q)| Some((q.name.to_string(), decode(p, with.get(&q.name)?)?)));
                let seed = match json.get("seed") {
                    Some(written) => u64::try_from(written.as_int()?).ok()?,
                    None => 0,
                };
                Counterexample::Trace(BrokenTrace {
                    start,
                    seed,
                    faults: None,
                    prefix: calls(json.get("prefix")?)?,
                    steps: calls(json.get("steps")?)?,
                    others: others.collect::<Option<_>>()?,
                    broke_at: count(json.get("brokeAt")?)?,
                })
            }
            Check::Row(..) | Check::Test(_) | Check::Property(_) => return None,
        };
        Some(Found { case, how: json.get("how")?.as_str()?.to_string(), from: count(json.get("from")?)? })
    }
}

fn states(p: &Program) -> impl Iterator<Item = String> {
    p.states.iter().map(|s| p.qualified(&s.info))
}
