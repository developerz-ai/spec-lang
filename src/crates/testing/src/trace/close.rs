//! A close trace: some of the rules, about a few of the things that the world holds, near the moments that this one keeps.
//! What a program does wrong shows mostly in several calls about the same thing, and calls drawn from all there is seldom
//! meet. Some of the rules, since other mistakes show only where nobody does one of them.

use crate::generate::Draw;
use crate::scenario::Ctx;
use spec_lang_engine::{Value, World};
use spec_lang_ir::RuleId;
use spec_lang_ir::laws::{Thing, things};
use spec_lang_world::{Rng, choice};

/// Of four traces in a row the last two are close, so every second one of those with a drawn start, and of the others.
pub(crate) fn is_close(i: u32) -> bool {
    i % 4 >= 2
}

/// What a close trace is about.
#[derive(Debug)]
pub(crate) struct Close {
    /// The rules it calls.
    pub(super) rules: Vec<RuleId>,
    things: Vec<(Thing, Few)>,
}

/// The things of one type that it knows, and how many it may.
#[derive(Debug)]
struct Few {
    most: usize,
    known: Vec<Value>,
}

impl Close {
    pub(crate) fn draw(ctx: &Ctx<'_>, rng: &mut Rng, calls: &[RuleId]) -> Self {
        let mut rules = calls.to_vec();
        rules.retain(|_| rng.chance(1, 2));
        if rules.is_empty() {
            rules = calls.to_vec();
        }
        let marks = ctx.marks;
        let things = things(ctx.prog, calls, |x| marks.param(x), |s| marks.state(s));
        let few = |thing| (thing, Few { most: choice::few(rng), known: Vec::new() });
        Close { rules, things: things.into_iter().map(few).collect() }
    }

    /// While it knows fewer things of a type than it may, one more of those that are there joins them.
    pub(super) fn looks(&mut self, world: &World, rng: &mut Rng) {
        for (thing, few) in &mut self.things {
            while few.known.len() < few.most {
                let mut others: Vec<&Value> = Vec::new();
                for key in thing.states.iter().filter_map(|s| world.states.get(s.index())).flat_map(keys) {
                    if !few.known.contains(key) && !others.contains(&key) {
                        others.push(key);
                    }
                }
                let Some(one) = rng.pick(&others) else { break };
                few.known.push((*one).clone());
            }
        }
    }

    /// What parameter `i` of `rule` is about. `None`: it is drawn as in any trace.
    pub(super) fn argument(&self, rule: RuleId, i: usize, draw: &mut Draw<'_>) -> Option<Value> {
        let (_, few) = self.things.iter().find(|(thing, _)| thing.params.contains(&(rule, i)))?;
        let is_one = !few.known.is_empty() && (few.known.len() == few.most || draw.keeps());
        if is_one { draw.one_of(&few.known) } else { None }
    }
}

fn keys(state: &Value) -> Vec<&Value> {
    match state {
        Value::Map(m) => m.keys().collect(),
        Value::Set(xs) => xs.iter().collect(),
        _ => Vec::new(),
    }
}
