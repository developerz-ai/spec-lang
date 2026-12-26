//! Runs of the evaluator at a place: whether the terms of the step and of the laws are what it does, and whether some
//! step from a world that is allowed breaks a law. What is proven is tried like everything else.

use super::Break;
use super::judge::{Made, Verdict, verdict};
use super::stage::{Looked, Room, Stage, starts_traces};
use crate::audit::{Branches, Past, Stopped, TRIES, Went, goes, place, said_of, same, truth_of_facts};
use crate::draw::{self, Decl, Ended, Ran, Start};
use crate::encode::law::Place;
use crate::encode::{Encoder, Entry, Since, Way};
use crate::fill::Filler;
use crate::model::Model;
use crate::run::{LOOKS, Options};
use crate::solve::{Asked, Case, Part, Reach, reach};
use crate::value::{Val, val};
use spec_lang_ir::{LawId, Mentions, RuleId};
use spec_lang_lir::eval::show::said;
use spec_lang_lir::eval::value::Value;
use spec_lang_lir::eval::{Around, Draw, Machine, draw as drawn};
use spec_lang_lir::{LTy, Law, Param, StateRole, set_of};
use spec_lang_proof::TermId;
use spec_lang_world::{Rng, seed_for};
use std::collections::{BTreeMap, BTreeSet};

/// How many times as many starts are drawn for a law without a proof.
const MORE: u32 = 20;
/// Calls that lead to a start, at most.
const WALK: u64 = 8;
/// Sets of a law's other parameters for one start.
const SETS: usize = 4;

/// What the runs are written with.
#[derive(Clone, Copy, Debug)]
pub(super) struct Written<'l> {
    pub stage: Stage,
    pub mentions: Option<&'l Mentions>,
    pub options: Options,
}

/// Runs at one place.
pub(super) struct Trial<'a, 'l> {
    room: &'a mut Room<'l>,
    at: &'a Machine<'l>,
    of: Written<'l>,
    looks: u64,
    looked: Looked,
    /// What the runs showed of each way of the encoder's.
    ways: Vec<Went>,
    /// The places that the evaluation of a law got past.
    past: BTreeMap<LawId, BTreeSet<Past>>,
}

/// Where a law is asked: the start, and whether calls led there.
#[derive(Clone, Debug)]
struct From<'l> {
    start: Start<'l>,
    reached: bool,
}

impl<'a, 'l> Trial<'a, 'l> {
    pub fn new(room: &'a mut Room<'l>, at: &'a Machine<'l>, of: Written<'l>) -> Self {
        let ways = vec![Went::default(); room.enc.ways.len()];
        Trial {
            room,
            at,
            of,
            looks: u64::from(of.options.steps) * LOOKS,
            looked: Looked::default(),
            ways,
            past: BTreeMap::new(),
        }
    }

    /// Tries each of `laws`; those that are `open` with more starts, until a run breaks them.
    pub fn run(mut self, laws: &[LawId], open: &BTreeMap<LawId, Vec<Case>>) -> Looked {
        for &l in laws {
            self.looked.laws.entry(l).or_default();
        }
        for (&l, cases) in open {
            for (n, case) in (0..).zip(cases) {
                self.case(l, case, n);
            }
        }
        let runs = self.of.options.runs;
        for n in 0..runs.saturating_mul(MORE) {
            let of: Vec<LawId> = laws
                .iter()
                .copied()
                .filter(|l| n < runs || open.contains_key(l) && self.looked.laws[l].broken.is_none())
                .filter(|l| n == 0 || self.varies(*l))
                .collect();
            if of.is_empty() || self.looks == 0 {
                break;
            }
            // Each law has draws of its own: it may be about numbers that no rule names.
            for l in of {
                let Some(from) = self.start(l, n) else { continue };
                self.weigh(l, &from, n);
            }
            if n + 1 == runs {
                laws.iter().for_each(|&l| self.go_everywhere(l));
            }
        }
        for &l in laws {
            let Some(all) = self.room.ways.get(&l).cloned() else { continue };
            let branches = Branches::of(&self.room.enc.ways[all.clone()], &self.ways[all]);
            self.looked.laws.entry(l).or_default().branches = branches;
        }
        self.looked
    }

    /// Asks the law where no run went yet through what it says: from what the search leaves open there. What a rule does
    /// is held against its runs where the rule itself is looked at. Nor in the world the program starts from: that is one.
    fn go_everywhere(&mut self, l: LawId) {
        if self.of.stage == Stage::Start {
            return;
        }
        let mut n = self.of.options.runs.saturating_mul(MORE);
        for w in self.room.ways.get(&l).cloned().into_iter().flatten() {
            if self.ways[w].gone || self.looks == 0 {
                continue;
            }
            match self.open_at(l, w) {
                Reach::Never => self.ways[w].never = true,
                Reach::By(case) => {
                    for _ in 0..TRIES {
                        if !self.ways[w].gone && self.looked.laws[&l].broken.is_none() {
                            self.case(l, &case, n);
                            n = n.saturating_add(1);
                        }
                    }
                }
                Reach::Unknown => {}
            }
        }
    }

    fn open_at(&mut self, l: LawId, w: usize) -> Reach {
        let Way { at, when, .. } = self.room.enc.ways[w].clone();
        let others = self.room.of_others(l, &|_| false);
        let facts = self.room.enc.log[..at].iter().enumerate().filter_map(|(n, e)| match e {
            Entry::Fact { term, since, .. } if *since != Since::Machine => Some((n, *term)),
            Entry::Fact { .. } | Entry::Claim(_) => None,
        });
        let known: Vec<TermId> =
            facts.filter(|(n, _)| !others.iter().any(|entries| entries.contains(n))).map(|(_, t)| t).collect();
        let terms = &mut self.room.enc.terms;
        let Ok(goal) = terms.and(&when).and_then(|goes| terms.not(goes)) else { return Reach::Unknown };
        let steps = self.of.options.steps;
        reach(&Asked { bank: &terms.bank, known: &known, goal }, steps, &mut self.looks)
    }

    /// Whether one run of the law differs from another.
    fn varies(&self, l: LawId) -> bool {
        matches!(self.of.stage, Stage::World | Stage::Answers | Stage::Step(_))
            || self.at.lir.law(l).others().next().is_some()
    }

    fn rule(&self) -> Option<RuleId> {
        if let Stage::Step(r) = self.of.stage { Some(r) } else { None }
    }

    /// Start `n`: the world the program starts from, a drawn one, or one that calls lead to.
    fn start(&mut self, l: LawId, n: u32) -> Option<From<'l>> {
        let (at, lir) = (self.at, self.at.lir);
        let law = lir.law(l);
        let seed = self.of.options.seed;
        let mentions = if n % 4 < 2 { self.of.mentions.unwrap_or(&law.mentions) } else { &law.mentions };
        let mut rng = Rng::new(seed_for(seed, &format!("{}#{:?}", law.info.qualified, self.of.stage), u64::from(n)));
        let world = match (self.of.stage, n % 3) {
            (Stage::Start | Stage::Values, _) | (_, 0) => at.world.clone(),
            (_, 1) => self.any(law, mentions, &mut rng),
            _ => self.walk(law, mentions, &mut rng),
        };
        let reached = n % 3 != 1 || world == at.world;
        let args = match self.rule() {
            Some(r) => {
                let (args, steps) = draw::args_of(at, Decl::Rule(r), &world, mentions, &mut rng);
                self.spend(steps);
                args?
            }
            None => Vec::new(),
        };
        Some(From { start: Start { world, args }, reached })
    }

    fn spend(&mut self, steps: u64) {
        self.looks = self.looks.saturating_sub(steps);
    }

    /// A world of the declared types, as a check draws one: what the kernel keeps, a device, and what somebody owns are
    /// as the program starts with them. The time is any where it passes.
    fn any(&mut self, law: &Law, mentions: &'l Mentions, rng: &mut Rng) -> Vec<Value<'l>> {
        let (at, lir) = (self.at, self.at.lir);
        let (mut world, steps) = draw::world_of(at, mentions, rng);
        self.spend(steps);
        let now = lir.kernel.as_ref().filter(|_| law.timed).map(|k| k.now.index());
        for (i, (s, v)) in lir.states.iter().zip(&mut world).enumerate() {
            if s.role != StateRole::Program && Some(i) != now {
                v.clone_from(&at.world[i]);
            }
        }
        world
    }

    /// The world some calls of the law's rules make of the first one.
    fn walk(&mut self, law: &'l Law, mentions: &'l Mentions, rng: &mut Rng) -> Vec<Value<'l>> {
        let at = self.at;
        let rules: Vec<RuleId> = law.start_rules.iter().chain(&law.traced).chain(&law.fires).copied().collect();
        let mut world = at.world.clone();
        for _ in 0..=rng.below(WALK) {
            let Some(&r) = rng.pick(&rules) else { break };
            let (args, steps) = draw::args_of(at, Decl::Rule(r), &world, mentions, rng);
            self.spend(steps);
            let Some(args) = args else { continue };
            let ran = self.ran(r, &Start { world: world.clone(), args });
            if let Ended::Gives(_) = ran.ended {
                world = ran.world;
            }
        }
        world
    }

    fn ran(&mut self, r: RuleId, from: &Start<'l>) -> Ran<'l> {
        let ran = draw::run(self.at, Decl::Rule(r), from);
        self.spend(ran.steps);
        let lir = self.at.lir;
        let by = if let Ended::Stops(d) = &ran.ended { Some(&**d) } else { None };
        let by = by.filter(|_| ran.enters(lir, Decl::Rule(r)));
        let call = || draw::call(lir, Decl::Rule(r), from);
        Stopped::note(self.looked.stopped.entry(r).or_default(), lir, by, &ran.trail.failed, call);
        ran
    }

    /// Asks one law where the search left it open: what that case says of the inputs, anything else as the program starts
    /// with it, or drawn.
    fn case(&mut self, l: LawId, case: &Case, n: u32) {
        let lir = self.at.lir;
        let law = lir.law(l);
        let Some(mut from) = self.start(l, n * 3) else { return };
        let (args, world, others) = {
            let room = &*self.room;
            let (args, world) = match &room.place {
                Place::Step(s) => (&s.inputs.args[..], &s.inputs.world[..]),
                Place::World(w) => (&[][..], &w[..]),
                Place::Nowhere => (&[][..], &[][..]),
            };
            let others = room.here.get(&l).map_or(&[][..], |said| &said.others[..]);
            let said = |of: &[TermId]| -> Vec<Option<Part>> {
                of.iter().map(|&v| said_of(&room.enc.terms, case, v).cloned()).collect()
            };
            (said(args), said(world), said(others))
        };
        let mut rng = Rng::new(seed_for(self.of.options.seed, &law.info.qualified, u64::from(n)));
        let Some(mut with) = self.others(law, &from.start.world, &mut rng) else { return };
        let mut there = from.clone();
        let around = from.start.world.clone();
        let mut machine = self.at.fork();
        let params = self.rule().into_iter().flat_map(|r| &lir.rule(r).params);
        let Encoder { terms, sorts, .. } = &mut self.room.enc;
        let new = Draw::new(&mut rng, Around::world(&around), &law.mentions);
        let mut filler = Filler { terms, sorts, machine: &mut machine, new };
        for ((to, part), p) in from.start.args.iter_mut().zip(&args).zip(params) {
            filler.put(to, part.as_ref(), &p.ty, &p.check);
        }
        there.start.args.clone_from(&from.start.args);
        for ((to, part), s) in there.start.world.iter_mut().zip(&world).zip(&lir.states) {
            if s.role == StateRole::Program {
                filler.put(to, part.as_ref(), &s.ty, &s.check);
            }
        }
        there.reached = there.start.world == self.at.world;
        for ((to, part), p) in with.iter_mut().zip(&others).zip(law.others()) {
            filler.put(to, part.as_ref(), &p.ty, &p.check);
        }
        // The same call in the first world says more, when that breaks the law too.
        for from in [from, there] {
            let ran = self.rule().map(|r| self.ran(r, &from.start));
            if ran.as_ref().is_none_or(|ran| matches!(ran.ended, Ended::Gives(_) | Ended::Fails(_)))
                && !self.ask(l, &from, ran.as_ref(), &with)
            {
                return;
            }
        }
    }

    /// Asks one law at one start, of a few values of its other parameters.
    fn weigh(&mut self, l: LawId, from: &From<'l>, n: u32) {
        let law = self.at.lir.law(l);
        let ran = self.rule().map(|r| self.ran(r, &from.start));
        if ran.as_ref().is_some_and(|ran| !matches!(ran.ended, Ended::Gives(_) | Ended::Fails(_))) {
            // It makes no step.
            return;
        }
        let ended = ran.as_ref();
        let seed =
            seed_for(self.of.options.seed, &format!("{}#with{:?}", law.info.qualified, self.of.stage), u64::from(n));
        let mut rng = Rng::new(seed);
        let sets = if law.others().next().is_none() { 1 } else { SETS };
        for set in 0..sets {
            let world = ended.filter(|_| set % 2 == 0).map_or(&from.start.world, |ran| &ran.world);
            let Some(others) = self.others(law, world, &mut rng) else { return };
            if !self.ask(l, from, ended, &others) {
                return;
            }
        }
    }

    /// Asks one law once. No when that broke it.
    fn ask(&mut self, l: LawId, from: &From<'l>, ended: Option<&Ran<'l>>, others: &[Value<'l>]) -> bool {
        let verdict = self.verdict(l, from, ended, others);
        let allowed = self.hold(l, from, ended, others, verdict);
        // In a trace that starts from a drawn world only the law's own rules are called. Any other builds a start, and
        // that from the first world on.
        let law = self.at.lir.law(l);
        let is_step = self.rule().is_none_or(|r| law.traced.contains(&r) || law.fires.contains(&r));
        let seen = self.looked.laws.entry(l).or_default();
        match verdict {
            // Whether it is true everywhere is not what is asked there.
            Verdict::False if self.of.stage == Stage::Answers => {}
            Verdict::True if allowed || from.reached => seen.held += 1,
            Verdict::False | Verdict::Fails if (allowed && is_step || from.reached) && seen.broken.is_none() => {
                let broken = self.smallest(l, from.clone(), others, verdict);
                self.looked.laws.entry(l).or_default().broken = Some(broken);
                return false;
            }
            Verdict::True | Verdict::False | Verdict::Fails | Verdict::None => {}
        }
        true
    }

    fn others(&mut self, law: &'l Law, world: &[Value<'l>], rng: &mut Rng) -> Option<Vec<Value<'l>>> {
        let mut m = self.at.fork();
        let from = m.steps_left();
        let mut new = Draw::new(rng, Around::world(world), &law.mentions);
        let all = law.others().map(|p| drawn(&mut m, &mut new, &p.labels, &p.check).ok()).collect();
        self.spend(from - m.steps_left());
        all
    }

    /// What the evaluator says of the law: of the step, of the world where there is none.
    fn verdict(&mut self, l: LawId, from: &From<'l>, ran: Option<&Ran<'l>>, others: &[Value<'l>]) -> Verdict {
        let Start { world, args } = &from.start;
        let step = ran.zip(self.rule()).and_then(|(ran, r)| Made::of(self.at, r, world, args, ran));
        let (verdict, steps) =
            verdict(self.at, l, world, step.as_ref().as_slice(), others, Some(self.past.entry(l).or_default()));
        self.spend(steps);
        verdict
    }

    /// Holds the terms against a run and what the evaluator says of the law. The answer is whether the start is one that
    /// the laws allow.
    fn hold(
        &mut self,
        l: LawId,
        from: &From<'l>,
        ran: Option<&Ran<'l>>,
        others: &[Value<'l>],
        verdict: Verdict,
    ) -> bool {
        let lir = self.at.lir;
        let behind = ran.map(|ran| {
            let world = if matches!(ran.ended, Ended::Gives(_)) { &ran.world } else { &from.start.world };
            From { start: Start { world: world.clone(), args: Vec::new() }, reached: from.reached }
        });
        let verdict = match &behind {
            // What the terms are of: the world behind the step alone, for a law that is asked there.
            Some(behind) if starts_traces(lir, l) => self.verdict(l, behind, None, others),
            // Of a law that asks of states and of steps, what it asks of the step alone: it may be false of a world.
            Some(behind)
                if verdict == Verdict::False
                    && [from, behind].into_iter().any(|w| self.verdict(l, w, None, others) != Verdict::True) =>
            {
                Verdict::None
            }
            _ => verdict,
        };
        // Of the world before the step alone, where the terms say it too.
        let first = if ran.is_some() && self.room.before.contains_key(&l) {
            self.verdict(l, from, None, others)
        } else {
            Verdict::None
        };
        let vars = self.inputs(l, from, others);
        let gave = ran.and_then(|ran| match &ran.ended {
            Ended::Gives(v) => self.untyped(v, &lir.rule(self.rule()?).result),
            Ended::Fails(f) => self.untyped(&Value::Failure(f.clone()), &LTy::Failure),
            Ended::Stops(_) | Ended::Undecided => None,
        });
        let after = ran.map_or(&[][..], |ran| &ran.world);
        let after: Vec<Option<Val>> = lir.states.iter().zip(after).map(|(s, v)| self.untyped(v, &s.ty)).collect();
        let room = &mut *self.room;
        let others = room.of_others(l, &|_| true);
        let log = std::mem::take(&mut room.enc.log);
        let mut wrong = Vec::new();
        let ways = std::mem::take(&mut room.enc.ways);
        let mut model = Model::new(&mut room.enc, self.at, vars, self.looks);
        let tried = truth_of_facts(&mut model, &log, &others, &mut wrong);
        if let (Place::Step(s), Some(ran)) = (&room.place, ran) {
            same(&mut model, &s.outcome, &ran.ended, gave, &after, (lir.has_labels(), &mut wrong));
        }
        // Where the law is said in terms, they say what the evaluator does.
        let here = room.here.get(&l).map(|said| (said.holds, verdict));
        for (holds, verdict) in here.into_iter().chain(room.before.get(&l).map(|before| (before.said.holds, first))) {
            if let (Some(term), true) = (model.truth(holds), verdict != Verdict::None)
                && term != (verdict == Verdict::True)
            {
                let law = &lir.law(l).info.name;
                wrong.push(format!("`{law}` is {verdict:?} on a run, and {term} in the terms: {}", model.show(holds)));
            }
        }
        let mut under = lir.law(l).starts_under.iter();
        let allowed = under.all(|k| room.before.get(k).is_some_and(|before| model.truth(before.allows) == Some(true)));
        for w in room.ways.get(&l).cloned().into_iter().flatten() {
            if self.ways[w].gone {
                continue;
            }
            let goes = goes(&mut model, &ways[w]);
            self.ways[w].told |= goes.is_some();
            // Of a member the terms do not say it, and the evaluation of the law does.
            let is_past =
                ways[w].text().is_some_and(|at| self.past.get(&l).is_some_and(|past| past.contains(&place(at))));
            self.ways[w].gone = goes == Some(true) || goes.is_none() && is_past;
            if goes == Some(true) && self.ways[w].never {
                wrong.push(format!("`{}` goes where the terms say that no run does", lir.law(l).info.name));
            }
        }
        self.looks = model.looks;
        self.looked.tried.extend(tried);
        (room.enc.log, room.enc.ways) = (log, ways);
        if self.looks == 0 {
            // What was not worked out to the end shows nothing.
            return false;
        }
        for w in wrong {
            if self.looked.wrong.len() < 3 {
                self.looked.wrong.push(w);
            }
        }
        allowed
    }

    /// The values of the variables on this run.
    fn inputs(&mut self, l: LawId, from: &From<'l>, others: &[Value<'l>]) -> BTreeMap<TermId, Val> {
        let lir = self.at.lir;
        let mut all: Vec<(TermId, &Value<'l>, &LTy)> = Vec::new();
        let states = lir.states.iter().map(|s| &s.ty).zip(&from.start.world);
        match &self.room.place {
            Place::Step(s) => {
                let params = self.rule().into_iter().flat_map(|r| &lir.rule(r).params);
                all.extend(s.inputs.args.iter().zip(params.zip(&from.start.args)).map(|(&t, (p, v))| (t, v, &p.ty)));
                all.extend(s.inputs.world.iter().zip(states).map(|(&t, (ty, v))| (t, v, ty)));
            }
            Place::World(w) if matches!(self.of.stage, Stage::World | Stage::Answers) => {
                all.extend(w.iter().zip(states).map(|(&t, (ty, v))| (t, v, ty)));
            }
            Place::World(_) | Place::Nowhere => {}
        }
        let params = || lir.law(l).others().zip(others);
        let said = self.room.here.get(&l).into_iter().chain(self.room.before.get(&l).map(|before| &before.said));
        for said in said {
            all.extend(said.others.iter().zip(params()).map(|(&t, (p, v))| (t, v, &p.ty)));
        }
        all.into_iter().filter_map(|(t, v, ty)| Some((t, self.untyped(v, ty)?))).collect()
    }

    fn untyped(&mut self, v: &Value<'l>, t: &LTy) -> Option<Val> {
        val(&mut self.room.enc.sorts, &mut self.room.enc.terms, v, t).ok()?
    }

    /// A smaller start and smaller values of the law's other parameters that break it in the same way.
    fn smallest(&mut self, l: LawId, from: From<'l>, others: &[Value<'l>], how: Verdict) -> Break {
        let (at, lir) = (self.at, self.at.lir);
        let law = lir.law(l);
        let rule = self.rule();
        let of_rule = rule.map_or(&[][..], |r| &lir.rule(r).params);
        let params: Vec<&Param> = of_rule.iter().chain(law.others()).collect();
        let reached = from.reached;
        let From { start: Start { world, mut args }, .. } = from;
        args.extend_from_slice(others);
        // A world that calls lead to is kept as it is: a smaller one may be one that none does.
        let Start { world, mut args } = draw::shrink_from(at, &params, Start { world, args }, !reached, |s| {
            let (args, others) = s.args.split_at(of_rule.len());
            let from = From { start: Start { world: s.world.clone(), args: args.to_vec() }, reached };
            let ran = rule.map(|r| self.ran(r, &from.start));
            if ran.as_ref().is_some_and(|ran| !matches!(ran.ended, Ended::Gives(_) | Ended::Fails(_))) {
                return false;
            }
            let verdict = self.verdict(l, &from, ran.as_ref(), others);
            verdict == how && (reached || self.hold(l, &from, ran.as_ref(), others, verdict))
        });
        let others = args.split_off(of_rule.len());
        let start = Start { world, args };
        let with = law.others().zip(&others).map(|(p, v)| (p.name.clone(), said(lir, set_of(&p.labels), v)));
        Break {
            calls: rule.map(|r| draw::call(lir, Decl::Rule(r), &start)).into_iter().collect(),
            fails: how == Verdict::Fails,
            world: draw::world(at, &start),
            with: with.collect(),
            reached: reached || start.world == at.world,
        }
    }
}
