//! A close trace (`README.md`, Close traces): some of the rules, about a few of the things that the world holds, near the
//! moments that this one keeps.

use super::generate::Draw;
use super::machine::{Halted, Machine};
use super::numbers::Nanos;
use super::reach::Around;
use super::run::Ctx;
use super::trace::Next;
use super::value::Value;
use crate::program::Law;
use spec_lang_ir::laws::Thing;
use spec_lang_ir::{LabelSet, RuleId};
use spec_lang_world::{Rng, choice};

/// What a close trace is about: of each type of things those that it knows, and how many it may.
pub(super) struct Close<'l> {
    /// The rules it calls.
    pub(super) rules: Vec<RuleId>,
    things: Vec<(&'l Thing, usize, Vec<Value<'l>>)>,
}

impl<'l> Close<'l> {
    /// Of trace number `i`; `None` where that is as any other.
    pub(super) fn draw(law: &'l Law, i: u32, rng: &mut Rng) -> Option<Self> {
        if i % 4 < 2 {
            return None;
        }
        let mut rules = law.traced.clone();
        rules.retain(|_| rng.chance(1, 2));
        if rules.is_empty() {
            rules.clone_from(&law.traced);
        }
        Some(Close { rules, things: law.things.iter().map(|thing| (thing, choice::few(rng), Vec::new())).collect() })
    }

    /// While it knows fewer things of a type than it may, one more of those that are there joins them.
    pub(super) fn looks(&mut self, world: &[Value<'l>], rng: &mut Rng) {
        for (thing, most, known) in &mut self.things {
            while known.len() < *most {
                let mut others: Vec<&Value<'l>> = Vec::new();
                for key in thing.states.iter().filter_map(|s| world.get(s.index())).flat_map(keys) {
                    if !known.contains(key) && !others.contains(&key) {
                        others.push(key);
                    }
                }
                let Some(one) = rng.pick(&others) else { break };
                known.push((*one).clone());
            }
        }
    }

    /// What parameter `i` of `rule` is about. `None`: it is drawn as in any trace.
    pub(super) fn argument(&self, rule: RuleId, i: usize, draw: &mut Draw<'_, 'l>) -> Option<Value<'l>> {
        let (_, most, known) = self.things.iter().find(|(thing, ..)| thing.params.contains(&(rule, i)))?;
        let is_one = !known.is_empty() && (known.len() == *most || draw.keeps());
        if is_one { draw.one_of(known) } else { None }
    }
}

fn keys<'v, 'l>(state: &'v Value<'l>) -> Vec<&'v Value<'l>> {
    match state {
        Value::Map(m) => m.keys().collect(),
        Value::Set(xs) => xs.iter().collect(),
        _ => Vec::new(),
    }
}

/// Time goes to the next moment: one at which something is due, or one that the world keeps, or a length of the program
/// after it. `None`: nothing is to come.
pub(super) fn moment<'l>(ctx: &Ctx<'l>, m: &mut Machine<'l>, rng: &mut Rng) -> Halted<'l, Option<Next<'l>>> {
    let (now, falls) = (m.now(), m.due_next()?);
    let kept = Around::world(&m.seen()).numbers::<Nanos>(ctx.lir, LabelSet::NONE);
    let edges = kept.iter().flat_map(|Nanos(t)| ctx.lir.durations.iter().map(|d| t.saturating_add(*d)));
    let kept = edges.filter(|t| *t > now).min();
    let due = falls.map(|(at, _)| at.max(now));
    let next = if due.is_some() && kept.is_some() && rng.chance(1, 2) { due } else { kept.or(due) };
    let Some(next) = next else { return Ok(None) };
    Ok(Some(match (choice::near(rng, next - now), falls) {
        (None, Some((_, n))) if due == Some(next) => Next::Due(choice::one_of(rng, n)),
        (by, _) => Next::Advance(by.unwrap_or(next - now)),
    }))
}
