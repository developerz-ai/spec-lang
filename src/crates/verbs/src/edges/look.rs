//! Looking for the edge of each choice: a call on one side of it, moved one number at a time until it is on the other.

use super::ints::{Case, Leaf, Numbered, Of};
use super::points::Point;
use crate::gave::{EACH, Gave, Kind as How, made};
use crate::less::{instead, is_simple, less};
use crate::numbers::steps;
use spec_lang_diag::Diag;
use spec_lang_engine::display::exact;
use spec_lang_engine::watch::Allowance;
use spec_lang_engine::{Value, World};
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use spec_lang_testing::{Config, Place, Sampler, examples};
use spec_lang_types::Checked;
use spec_lang_world::choice::length;
use spec_lang_world::{Rng, seed_for};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

/// What one call may take, and all of them together.
const STEPS: Allowance = Allowance { together: u64::MAX, each: EACH };
const ENOUGH: u64 = 20_000_000;

/// The bytes of the questions whose answers are kept: each has a world of its own. A question that finds no room is asked again.
const MOST_KNOWN: u64 = 64 << 20;

/// What a second world is to read, in letters of the first.
const SECOND_WORLD: usize = 8;

/// A number is moved by up to two to this; near an edge that is known, by less. A day is two to the 46 nanoseconds.
const FAR: u32 = 40;
const NEAR: u32 = 12;
const FAR_IN_TIME: u32 = 46;
const FARTHEST: u32 = 126;

/// The calls from which the edge of one choice is looked for, and how often what was found is tried smaller.
const TRIES: u32 = 16;
const SMALLER: u32 = 300;

/// The numbers of one call that are made as small as they get, of those that turn a choice over.
const LEAVES: usize = 4;

/// A call, and how it ended.
#[derive(Clone, Debug)]
pub(super) struct Shown {
    pub(super) case: Case,
    pub(super) gave: Gave,
}

/// What was found of one point: a call for which it holds and one for which it does not.
#[derive(Clone, Debug, Default)]
pub(super) struct Sides {
    pub(super) holds: Option<Shown>,
    pub(super) fails: Option<Shown>,
    /// The number that is all they differ in, by one step: nothing is between them.
    pub(super) at: Option<Leaf>,
    /// The calls it was looked for from, of each side.
    tries: [u32; 2],
}

struct Answer<Q, A> {
    of: Q,
    gives: A,
    /// The evaluation steps that it took.
    steps: u64,
}

/// The answers to what was asked before. By the number of the question: two
/// worlds are compared state by state, and most of thousands of them begin alike.
struct Known<Q, A> {
    answers: RefCell<BTreeMap<u64, Vec<Answer<Q, A>>>>,
    /// How many bytes the questions may still hold.
    room: Cell<u64>,
    #[cfg(test)]
    asked: Cell<usize>,
}

impl<Q, A> Default for Known<Q, A> {
    fn default() -> Self {
        Known {
            answers: RefCell::default(),
            room: Cell::new(MOST_KNOWN),
            #[cfg(test)]
            asked: Cell::default(),
        }
    }
}

/// How a call ended, and on which side of each point it was: `None` where that was not asked, or came out both ways.
type Ended = (Gave, Rc<[Option<bool>]>);

pub(super) struct Look<'a, 'p> {
    sampler: Sampler<'p>,
    p: &'p Program,
    points: &'a [Point],
    /// The search for one edge makes many calls that the one for another has made.
    calls: Known<Case, Option<Ended>>,
    /// Whether the laws allow a world.
    worlds: Known<World, bool>,
    d: DeclRef,
    places: Vec<Place<'p>>,
    at: Span,
    initial: World,
    /// The lengths of time that the program names, where a rule reads the clock.
    times: Option<Vec<i128>>,
}

/// The two calls beside an edge: the one for which the point holds first.
struct Edge {
    leaf: Leaf,
    holds: Shown,
    fails: Shown,
}

impl<'a, 'p> Look<'a, 'p> {
    pub(super) fn of(
        program: &'p Checked,
        d: DeclRef,
        params: &'p [Param],
        points: &'a [Point],
        cfg: Config,
    ) -> Result<Self, Diag> {
        let p = &program.prog;
        let mut sampler = Sampler::watching(program, cfg, STEPS);
        sampler.study(&mentions(p, d));
        let initial = sampler.interp()?.world;
        let places = params.iter().map(|x| sampler.place(x)).collect();
        let reads_clock = matches!(d, DeclRef::Rule(r) if p.reads_clock(r));
        let times = reads_clock.then(|| p.lengths().into_iter().collect());
        let (calls, worlds) = Default::default();
        Ok(Look { sampler, p, points, calls, worlds, d, places, at: p.info(d).name_span, initial, times })
    }

    /// The states that are not as they are at the beginning.
    pub(super) fn world<'c>(&self, case: &'c Case) -> Vec<(&'p StateDecl, &'c Value)> {
        let held = case.world.iter().flat_map(|w| &w.states).zip(&self.initial.states).zip(&self.p.states);
        held.filter(|((v, at_first), _)| v != at_first).map(|((v, _), s)| (s, v)).collect()
    }

    /// The sides of each point, and how many calls were begun from.
    pub(super) fn sides(&self, program: &Checked, cfg: Config) -> (Vec<Sides>, u32) {
        let mut out = vec![Sides::default(); self.points.len()];
        let steps = Allowance { together: ENOUGH / 4, each: ENOUGH / 4 };
        let known = examples(program, cfg, steps, &[self.d].into(), |_| true);
        let known = known.into_iter().map(|made| self.case(made.args, made.world, made.now)).collect::<Vec<_>>();
        let mut rng = Rng::new(seed_for(cfg.seed, "edges", 0));
        let mut runs = 0;
        let drawn = (0..cfg.runs).map_while(|_| Some(self.drawn(&mut rng)));
        for case in known.into_iter().map(Some).chain(drawn) {
            if self.sampler.spent() > ENOUGH || out.iter().all(|s| s.at.is_some()) {
                break;
            }
            runs += 1;
            let Some((gave, held)) = case.as_ref().and_then(|case| self.call(case)) else { continue };
            let Some(case) = case else { continue };
            for (point, sides) in out.iter_mut().enumerate() {
                let Some(held) = held[point].filter(|_| sides.at.is_none()) else { continue };
                let tries = &mut sides.tries[usize::from(held)];
                *tries += 1;
                if *tries <= TRIES
                    && let Some(edge) = self.best(point, &case)
                {
                    *sides =
                        Sides { holds: Some(edge.holds), fails: Some(edge.fails), at: Some(edge.leaf), tries: [0; 2] };
                    continue;
                }
                let side = if held { &mut sides.holds } else { &mut sides.fails };
                side.get_or_insert_with(|| Shown { case: case.clone(), gave: gave.clone() });
            }
        }
        for (point, sides) in out.iter_mut().enumerate().filter(|(_, sides)| sides.at.is_none()) {
            for side in [&mut sides.holds, &mut sides.fails] {
                *side = side.take().map(|shown| self.smaller(point, shown));
            }
        }
        (out, runs)
    }

    /// The same side of a point without an edge, by a call as small as it gets that ends in the same way.
    fn smaller(&self, point: usize, mut shown: Shown) -> Shown {
        let Some((side, _)) = self.held(point, &shown.case) else { return shown };
        let ends = shown.gave.kind();
        let mut left = SMALLER;
        loop {
            let size = self.size(&shown.case);
            let less = self.less(&shown.case).into_iter().map(|(case, _)| case);
            let less = less.filter(|case| self.size(case) < size).take_while(|_| {
                left = left.saturating_sub(1);
                left > 0
            });
            let mut next = less.filter_map(|case| self.held(point, &case));
            match next.find(|(held, less)| *held == side && less.gave.kind() == ends) {
                Some((_, less)) => shown = less,
                None => return shown,
            }
        }
    }

    fn case(&self, args: Vec<Value>, world: World, now: i128) -> Case {
        let world = Some(world).filter(|w| w.states != self.initial.states);
        Case { args, world, now: self.times.as_ref().map(|_| Value::Time(now)) }
    }

    /// A call with drawn arguments: every other one in a drawn world that no law rules out.
    fn drawn(&self, rng: &mut Rng) -> Option<Case> {
        let mut it = self.sampler.interp().ok()?;
        if rng.chance(1, 2) {
            it.world = self.sampler.world(rng).ok()??;
        }
        if let Some(times) = self.times.as_ref().filter(|_| rng.chance(1, 2)) {
            it.world.now = length(rng, times);
        }
        let world = it.world.clone();
        let args = self.sampler.values(&mut it, rng, self.at, &self.places).ok()?;
        let now = world.now;
        Some(self.case(args, world, now))
    }

    /// What `ask` says, or what it said when it was asked the same. What that took is spent again: how far the search
    /// comes does not hang on what is known.
    fn once<Q: Numbered, A: Clone>(&self, known: &Known<Q, A>, of: &Q, ask: impl FnOnce() -> A) -> A {
        #[cfg(test)]
        known.asked.set(known.asked.get() + 1);
        let number = of.number();
        let answers = known.answers.borrow();
        if let Some(known) = answers.get(&number).and_then(|all| all.iter().find(|x| x.of.is(of))) {
            self.sampler.charge(known.steps);
            return known.gives.clone();
        }
        drop(answers);
        let before = self.sampler.spent();
        let gives = ask();
        if let Some(room) = known.room.get().checked_sub(of.size()) {
            known.room.set(room);
            let answer = Answer { of: of.clone(), gives: gives.clone(), steps: self.sampler.spent() - before };
            known.answers.borrow_mut().entry(number).or_default().push(answer);
        }
        gives
    }

    /// Make the call. `None`: nobody can make it, or in no world that the laws allow.
    fn call(&self, case: &Case) -> Option<Ended> {
        self.once(&self.calls, case, || self.make(case))
    }

    fn make(&self, case: &Case) -> Option<Ended> {
        let mut it = self.sampler.interp().ok()?;
        if let Some(world) = &case.world {
            for (s, v) in self.p.states.iter().zip(&world.states) {
                it.conform_whole(v, &s.ty).ok()?.is_none().then_some(())?;
            }
            let is_allowed = || self.sampler.allows(world, &mut Rng::new(0)).unwrap_or(false);
            if !self.once(&self.worlds, world, is_allowed) {
                return None;
            }
            it.world = world.clone();
        }
        if let Some(now) = &case.now {
            let Value::Time(now @ 0..) = *now else { return None };
            it.world.now = now;
        }
        // What the laws and the types ran is none of it.
        self.sampler.came();
        let gave = made(&mut it, self.d, case.args.iter().cloned().map(Some).collect())?;
        let came = self.sampler.came();
        let held = self.points.iter().map(|point| point.held(&came)).collect();
        (!matches!(gave, Gave::NotTaken(_))).then_some((gave, held))
    }

    fn held(&self, point: usize, case: &Case) -> Option<(bool, Shown)> {
        let (gave, held) = self.call(case)?;
        Some((held[point]?, Shown { case: case.clone(), gave }))
    }

    /// Where `point` turns over when the number at `leaf` moves away from what it is in `case`, by up to two to the `far`.
    fn edge(&self, point: usize, case: &Case, leaf: Leaf, far: u32) -> Option<Edge> {
        let number = case.number(leaf)?;
        let from = steps(&number)?;
        let far = if let Value::Time(_) = number { far + FAR_IN_TIME } else { far };
        // From a number that is larger than that, down to the small ones.
        let far = if far < FAR { far } else { far.max(u128::BITS - from.unsigned_abs().leading_zeros()).min(FARTHEST) };
        let (side, _) = self.held(point, case)?;
        let at = |n: i128| self.held(point, &case.with(leaf, n));
        let is_other = |n: i128| at(n).map(|(held, _)| held != side);
        let (mut here, mut there) = turns(from, far, &is_other)?;
        while here.abs_diff(there) > 1 {
            let middle = here + (there - here) / 2;
            if is_other(middle) == Some(true) { there = middle } else { here = middle }
        }
        let ((a, near), (b, far)) = (at(here)?, at(there)?);
        let (holds, fails) = if a { (near, far) } else { (far, near) };
        (a != b).then_some(Edge { leaf, holds, fails })
    }

    /// The edge near `case`: of the numbers that turn the point over the one whose calls are the smallest. Another key of
    /// a map turns a guard over as well as a day too many, but it takes two entries to do so.
    fn best(&self, point: usize, case: &Case) -> Option<Edge> {
        let near = |case: &Case, leaves: Vec<Leaf>, far: u32| {
            let edges = leaves.into_iter().filter_map(|leaf| self.edge(point, case, leaf, far)).take(LEAVES);
            edges.map(|edge| self.smallest(point, edge)).collect::<Vec<_>>()
        };
        let of_caller = |leaf: &Leaf| matches!(leaf.of, Of::Arg(_) | Of::Now);
        let mut edges = near(case, case.leaves(), FAR);
        // What the caller says needs no second world: from a small case it may turn the point over too.
        let there = edges.iter().flat_map(|e| [(e.leaf, &e.holds.case), (e.leaf, &e.fails.case)]);
        let said = there.flat_map(|(found, case)| {
            let others = case.leaves().into_iter().filter(|leaf| of_caller(leaf) && *leaf != found);
            near(case, others.collect(), NEAR)
        });
        let said: Vec<Edge> = said.collect();
        edges.extend(said);
        edges.into_iter().min_by_key(|e| {
            let (len, text) = self.size(&e.holds.case);
            (len + if of_caller(&e.leaf) { 0 } else { SECOND_WORLD }, text)
        })
    }

    /// How much there is to read, then the text itself: of two as long the one with the lower digits is smaller. `true` is
    /// no less to read than `false`, which says that a flag plays no part.
    fn size(&self, case: &Case) -> (usize, String) {
        let world = self.world(case).into_iter().map(|(_, v)| v);
        let now = case.now.iter().filter(|now| **now != Value::Time(0));
        let text: String = case.args.iter().chain(now).chain(world).map(|v| exact(self.p, v)).collect();
        let text = text.replace("true", "truth");
        (text.len(), text)
    }

    /// The same edge with everything else as small as it gets. Where one side was refused for another reason, a call that
    /// goes through shows the edge better.
    fn smallest(&self, point: usize, mut edge: Edge) -> Edge {
        let fails = edge.fails.gave.kind();
        let mut left = SMALLER;
        loop {
            let (holds, size) = (edge.holds.gave.kind(), self.size(&edge.holds.case));
            let less = self.less_beside(&edge.holds.case, edge.leaf).into_iter().take_while(|_| {
                left = left.saturating_sub(1);
                left > 0
            });
            let next = less.filter_map(|(case, leaf)| self.edge(point, &case, leaf, NEAR)).find(|e| {
                let same = e.fails.gave.kind() == fails && [&holds, &How::Ok].contains(&&e.holds.gave.kind());
                same && self.size(&e.holds.case) < size
            });
            match next {
                Some(smaller) => edge = smaller,
                None => return edge,
            }
        }
    }

    /// [`Self::less`], each with a number to move: `leaf`, and where that is in what got smaller, any there.
    fn less_beside(&self, case: &Case, leaf: Leaf) -> Vec<(Case, Leaf)> {
        let mut out = Vec::new();
        for (less, of) in self.less(case) {
            if of.is_some_and(|of| of != leaf.of) {
                out.push((less, leaf));
            } else {
                let there: Vec<Leaf> = less.leaves().into_iter().filter(|l| l.of == leaf.of).collect();
                out.extend(there.into_iter().map(|leaf| (less.clone(), leaf)));
            }
        }
        out
    }

    /// The cases with one thing smaller, and which, or one number smaller wherever it stands.
    fn less(&self, case: &Case) -> Vec<(Case, Option<Of>)> {
        let mut out = Vec::new();
        let mut with = |less: Case, of: Option<Of>| out.push((less, of));
        if let Some(world) = &case.world {
            with(Case { world: None, ..case.clone() }, None);
            let others = world.states.iter().zip(&self.initial.states).enumerate();
            for (i, (v, at_first)) in others.filter(|(_, (v, at_first))| v != at_first) {
                for v in std::iter::once(at_first.clone()).chain(less(&self.sampler, v)) {
                    let mut world = world.clone();
                    world.states[i] = v;
                    let less = self.case(case.args.clone(), world, 0);
                    with(Case { now: case.now.clone(), ..less }, Some(Of::State(i)));
                }
            }
        }
        for now in case.now.iter().flat_map(|now| less(&self.sampler, now)) {
            with(Case { now: Some(now), ..case.clone() }, Some(Of::Now));
        }
        for (i, v) in case.args.iter().enumerate() {
            for v in less(&self.sampler, v) {
                let mut args = case.args.clone();
                args[i] = v;
                with(Case { args, ..case.clone() }, Some(Of::Arg(i)));
            }
        }
        for from in case.args.iter().filter(|v| is_simple(v)) {
            for to in less(&self.sampler, from) {
                let all = |xs: &[Value]| xs.iter().map(|x| instead(x, from, &to)).collect::<Vec<_>>();
                let world = case.world.as_ref().map(|w| World::new(all(&w.states)));
                with(Case { args: all(&case.args), world, now: case.now.clone() }, None);
            }
        }
        out
    }
}

/// Two numbers, the first on the side of `from` and the second on the other, going up and down from it in steps that
/// double. `is_other` is `None` where nobody can ask: past the end of a type, or behind another choice. The first such
/// step of each way is halved, or what lies just before that end would be jumped over.
fn turns(from: i128, far: u32, is_other: &dyn Fn(i128) -> Option<bool>) -> Option<(i128, i128)> {
    let mut ways = [(1, from, false), (-1, from, false)];
    for step in 0..far {
        for (sign, last, halved) in &mut ways {
            let Some(n) = from.checked_add(*sign * (1 << step)) else { continue };
            match is_other(n) {
                Some(true) => return Some((*last, n)),
                Some(false) => *last = n,
                None if *halved => {}
                None => {
                    *halved = true;
                    let mut end = n;
                    while last.abs_diff(end) > 1 {
                        let middle = *last + (end - *last) / 2;
                        match is_other(middle) {
                            Some(true) => return Some((*last, middle)),
                            Some(false) => *last = middle,
                            None => end = middle,
                        }
                    }
                }
            }
        }
    }
    None
}

#[cfg(test)]
#[allow(clippy::panic, clippy::unwrap_used)]
mod tests {
    use super::super::points::points;
    use super::*;
    use spec_lang_ir::load_sources;

    const HOLDS: &str = "state until: Map[Int, Time]; const MOST: Time = 1h;
        law none_far(t: Trace[is_over]) = t.states.all(w => w.until.values.all(it <= w.at + MOST));
        rule is_over(n: Int) -> Bool = if until.get(n).is(Some(at)) and at <= now() then true else false;";

    fn asked(ask: impl FnOnce(&Look<'_, '_>, &Checked)) {
        asked_with(MOST_KNOWN, ask);
    }

    /// `room`: the bytes of the questions whose answers are kept.
    fn asked_with(room: u64, ask: impl FnOnce(&Look<'_, '_>, &Checked)) {
        let p =
            load_sources(vec![("m".into(), "m.slg".into(), HOLDS.into())]).unwrap_or_else(|e| panic!("{}", e.render()));
        let program = Checked::typed(p).unwrap();
        let d = DeclRef::Rule(RuleId(0));
        let points = points(&program.prog, d);
        let params = &program.prog.rule(RuleId(0)).params;
        let look = Look::of(&program, d, params, &points, Config::default()).unwrap();
        look.calls.room.set(room);
        look.worlds.room.set(room);
        ask(&look, &program);
    }

    fn answered<Q, A>(known: &Known<Q, A>) -> usize {
        known.answers.borrow().values().map(Vec::len).sum()
    }

    /// A call in a world where a hold ends at `end`, made at `now`.
    fn case(look: &Look<'_, '_>, end: i128, now: i128) -> Case {
        let until = Value::Map(Rc::new([(Value::Int(1), Value::Time(end))].into()));
        look.case(vec![Value::Int(1)], World { now, ..World::new(vec![until]) }, now)
    }

    #[test]
    fn the_same_call_is_made_once_and_costs_the_same_again() {
        asked(|look, _| {
            let spent = |ask: &dyn Fn() -> Option<Ended>| {
                let before = look.sampler.spent();
                (ask().map(|(gave, held)| (format!("{gave:?}"), held)), look.sampler.spent() - before)
            };
            let first = spent(&|| look.call(&case(look, 5, 7)));
            assert!(first.0.is_some() && first.1 > 0, "{first:?}");
            assert_eq!(spent(&|| look.call(&case(look, 5, 7))), first);
            assert_eq!([answered(&look.calls), answered(&look.worlds)], [1, 1]);
        });
    }

    /// The time is no part of what makes two worlds equal, and a law may ask for it.
    #[test]
    fn another_time_is_another_question() {
        asked(|look, _| {
            let ends = |end, now| look.call(&case(look, end, now)).map(|(gave, _)| format!("{gave:?}"));
            assert_ne!(ends(5, 4), ends(5, 5));
            assert!(ends(3_600_000_000_009, 9).is_some() && ends(3_600_000_000_009, 8).is_none());
            assert_eq!([answered(&look.calls), answered(&look.worlds)], [4, 4]);
        });
    }

    /// What finds no room is asked again. That takes longer, and neither the answer nor the steps say so.
    #[test]
    fn nobody_can_tell_what_is_known() {
        let found = [MOST_KNOWN, 10_000, 0].map(|room| {
            let mut found = String::new();
            asked_with(room, |look, program| {
                found = format!("{:?} {}", look.sides(program, Config::default()), look.sampler.spent());
                assert_eq!(answered(&look.calls) == 0, room == 0);
            });
            found
        });
        assert!(found[0] == found[1] && found[1] == found[2], "{found:#?}");
    }

    /// Halving, and making smaller what was found, come to the same calls again and again.
    #[test]
    fn a_search_asks_for_more_calls_than_it_makes() {
        asked(|look, program| {
            let (sides, _) = look.sides(program, Config::default());
            assert!(sides.iter().any(|s| s.at.is_some()));
            let (asked, made) = (look.calls.asked.get(), answered(&look.calls));
            assert!(made * 3 < asked * 2, "{made} of {asked}");
            assert!(answered(&look.worlds) * 2 < made, "{} worlds", answered(&look.worlds));
        });
    }
}
