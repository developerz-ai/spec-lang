//! Looking for the edge of each choice: a call on one side of it, moved one number at a time until it is on the other.

use super::ints::{Case, Leaf, Of};
use super::points::Point;
use crate::gave::{EACH, Gave, Kind as How, made};
use crate::less::{instead, is_simple, less};
use crate::numbers::steps;
use spec_lang_diag::Diag;
use spec_lang_engine::display::exact;
use spec_lang_engine::watch::{Allowance, Came};
use spec_lang_engine::{Value, World};
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use spec_lang_testing::{Config, Place, Sampler, examples};
use spec_lang_types::Checked;
use spec_lang_world::choice::length;
use spec_lang_world::{Rng, seed_for};

/// What one call may take, and all of them together.
const STEPS: Allowance = Allowance { together: u64::MAX, each: EACH };
const ENOUGH: u64 = 20_000_000;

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

pub(super) struct Look<'p> {
    sampler: Sampler<'p>,
    p: &'p Program,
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

impl<'p> Look<'p> {
    pub(super) fn of(program: &'p Checked, d: DeclRef, params: &'p [Param], cfg: Config) -> Result<Self, Diag> {
        let p = &program.prog;
        let mut sampler = Sampler::watching(program, cfg, STEPS);
        sampler.study(&mentions(p, d));
        let initial = sampler.interp()?.world;
        let places = params.iter().map(|x| sampler.place(x)).collect();
        let reads_clock = matches!(d, DeclRef::Rule(r) if p.reads_clock(r));
        let times = reads_clock.then(|| p.lengths().into_iter().collect());
        Ok(Look { sampler, p, d, places, at: p.info(d).name_span, initial, times })
    }

    /// The states that are not as they are at the beginning.
    pub(super) fn world<'a>(&self, case: &'a Case) -> Vec<(&'p StateDecl, &'a Value)> {
        let held = case.world.iter().flat_map(|w| &w.states).zip(&self.initial.states).zip(&self.p.states);
        held.filter(|((v, at_first), _)| v != at_first).map(|((v, _), s)| (s, v)).collect()
    }

    /// The sides of each of `points`, and how many calls were begun from.
    pub(super) fn sides(&self, program: &Checked, points: &[Point], cfg: Config) -> (Vec<Sides>, u32) {
        let mut out = vec![Sides::default(); points.len()];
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
            let Some((came, gave)) = case.as_ref().and_then(|case| self.call(case)) else { continue };
            let Some(case) = case else { continue };
            for (point, sides) in points.iter().zip(&mut out) {
                let Some(held) = point.held(&came).filter(|_| sides.at.is_none()) else { continue };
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
        for (point, sides) in points.iter().zip(&mut out).filter(|(_, sides)| sides.at.is_none()) {
            for side in [&mut sides.holds, &mut sides.fails] {
                *side = side.take().map(|shown| self.smaller(point, shown));
            }
        }
        (out, runs)
    }

    /// The same side of a point without an edge, by a call as small as it gets that ends in the same way.
    fn smaller(&self, point: &Point, mut shown: Shown) -> Shown {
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

    /// Make the call. `None`: nobody can make it, or in no world that the laws allow.
    fn call(&self, case: &Case) -> Option<(Came, Gave)> {
        let mut it = self.sampler.interp().ok()?;
        if let Some(world) = &case.world {
            for (s, v) in self.p.states.iter().zip(&world.states) {
                it.conform_whole(v, &s.ty).ok()?.is_none().then_some(())?;
            }
            if !self.sampler.allows(world, &mut Rng::new(0)).ok()? {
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
        (!matches!(gave, Gave::NotTaken(_))).then_some((came, gave))
    }

    fn held(&self, point: &Point, case: &Case) -> Option<(bool, Shown)> {
        let (came, gave) = self.call(case)?;
        Some((point.held(&came)?, Shown { case: case.clone(), gave }))
    }

    /// Where `point` turns over when the number at `leaf` moves away from what it is in `case`, by up to two to the `far`.
    fn edge(&self, point: &Point, case: &Case, leaf: Leaf, far: u32) -> Option<Edge> {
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
    fn best(&self, point: &Point, case: &Case) -> Option<Edge> {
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
    fn smallest(&self, point: &Point, mut edge: Edge) -> Edge {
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
