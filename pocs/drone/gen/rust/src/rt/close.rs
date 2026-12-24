//! A close trace: some of the rules, about a few of the things that the world holds, near the moments that this one keeps.
//! What a program does wrong shows mostly in several calls about the same thing, and calls drawn from all there is seldom
//! meet. Some of the rules, since other mistakes show only where nobody does one of them.

use super::draw::Draw;
use super::program::{LawDecl, Program};
use super::rng::Rng;

/// What a close trace is about.
#[derive(Debug)]
pub struct Close<P: Program> {
    /// The rules it calls.
    rules: Vec<usize>,
    things: Vec<Few<P::Thing>>,
}

/// The things of one kind that it knows, and how many it may.
#[derive(Debug)]
struct Few<T> {
    kind: usize,
    most: usize,
    known: Vec<T>,
}

impl<P: Program> Close<P> {
    /// Of trace number `i`; `None` where that is as any other.
    pub fn draw(rng: &mut Rng, law: &LawDecl<P>, i: u32) -> Option<Self> {
        if i % 4 < 2 {
            return None;
        }
        let mut rules = law.traced.to_vec();
        rules.retain(|_| rng.chance(1, 2));
        if rules.is_empty() {
            rules = law.traced.to_vec();
        }
        let few = |kind: &usize| Few { kind: *kind, most: 1 + rng.count(3), known: Vec::new() };
        Some(Close { rules, things: law.things.iter().map(few).collect() })
    }

    /// The rules that a trace of the law calls, a `close` one or any other.
    pub fn rules(close: Option<&Self>, law: &LawDecl<P>) -> Vec<usize> {
        close.map_or_else(|| law.traced.to_vec(), |close| close.rules.clone())
    }
}

impl<P: Program> Draw<'_, P> {
    /// While a close trace knows fewer things of a kind than it may, one more of those that are there joins them.
    pub fn looks(&mut self, world: &P::World) {
        for few in self.close.iter_mut().flat_map(|close| &mut close.things) {
            while few.known.len() < few.most {
                let mut others: Vec<P::Thing> = Vec::new();
                for thing in P::things(world, few.kind) {
                    if !few.known.contains(&thing) && !others.contains(&thing) {
                        others.push(thing);
                    }
                }
                let Some(one) = self.rng.pick(&others) else { break };
                few.known.push(one.clone());
            }
        }
    }

    /// What an argument of this kind is about; `None` where it is drawn as in any trace.
    pub fn about(&mut self, kind: usize) -> Option<P::Thing> {
        let few = self.close.as_ref()?.things.iter().find(|few| few.kind == kind)?;
        let is_one = !few.known.is_empty() && (few.known.len() == few.most || self.rng.chance(1, 2));
        if is_one { self.rng.pick(&few.known).cloned() } else { None }
    }
}
