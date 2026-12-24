//! The laws of the program, asked of what a log says was called.
//!
//! A law speaks of the calls of some rules in a row, from any world that the laws allow. So each piece of a log in which
//! only those were called is a trace of it, from the world before its first call on. The calls that are shown are calls of
//! the log, with their values: some are left out, and none is made smaller.

use super::{Broken, LED, Step, Stretch, fewest};
use crate::Loaded;
use spec_lang_diag::Diag;
use spec_lang_engine::{Event, Interp, Value, World};
use spec_lang_ir::laws::{called, start_rules};
use spec_lang_ir::{LawId, Program};
use spec_lang_testing::{
    Allowance, BrokenTrace, Check, Choice, Config, Counterexample, Found, Next, Runner, Sampler, Since, Start, checks,
};
use spec_lang_types::Checked;
use spec_lang_world::draw::SETS;
use spec_lang_world::{Rng, seed_for};
use std::rc::Rc;

/// So many calls in a row are one trace. The next begins in the middle of it, so any `TOGETHER / 2` that follow each other
/// are together in one.
pub(super) const TOGETHER: usize = 100;

/// The evaluation steps that asking the laws may take: each trace, and all of them.
const STEPS: Allowance = Allowance { each: 20_000_000, together: 2_000_000_000 };

/// How many laws were asked, how many a log says nothing of, and those that are broken.
pub(super) struct Asked {
    pub(super) asked: usize,
    pub(super) unasked: usize,
    pub(super) broken: Vec<Broken>,
    /// Not all of the calls: it took too long.
    pub(super) ran_out: bool,
}

pub(super) fn ask<'p>(
    loaded: &'p Loaded<Checked>,
    sampler: &Sampler<'p>,
    fresh: Interp<'p>,
    stretches: &[Stretch],
    config: Config,
) -> Asked {
    let p = &loaded.program.prog;
    let runner = Runner::allowed(&loaded.program, config, STEPS);
    let mut asker = Asker { p, sampler, fresh, runner, seed: config.seed };
    let laws = checks(p).into_iter().filter_map(|c| if let Check::Law(l) = c { Some(l) } else { None });
    let of_calls = |l: &LawId| p.law(*l).trace().is_some() && !p.law(*l).is_of_pairs() && p.law(*l).given.is_empty();
    let (asked, others): (Vec<LawId>, Vec<LawId>) = laws.partition(of_calls);
    let mut broken = Vec::new();
    for l in &asked {
        let at_a_start = asker.at_a_start(*l, stretches);
        broken.extend(if at_a_start.is_some() { at_a_start } else { asker.of(*l, stretches) });
    }
    broken.sort_by_key(|b| b.line);
    Asked { asked: asked.len(), unasked: others.len(), broken, ran_out: asker.runner.ran_out() }
}

/// Calls that break a law: after how many of them it is false, 0 where it was before, and what there is to say.
struct Seen {
    after: usize,
    diag: Option<Diag>,
}

struct Asker<'p, 's> {
    p: &'p Program,
    sampler: &'s Sampler<'p>,
    /// As it was before the first call.
    fresh: Interp<'p>,
    runner: Runner<'p>,
    seed: u64,
}

impl Asker<'_, '_> {
    /// Whether `l` is false of a store as a line of the log has it.
    fn at_a_start(&self, l: LawId, stretches: &[Stretch]) -> Option<Broken> {
        // With other parameters it is asked of the calls.
        self.p.law(l).others().next().is_none().then_some(())?;
        let is_false = |s: &&Stretch| {
            let start = s.start.as_ref().filter(|_| s.line.is_some());
            let said = start.and_then(|start| self.sampler.says(l, start, &[], &[]).ok());
            said.is_some_and(|said| said.broke.is_some())
        };
        let line = stretches.iter().find(is_false)?.line?;
        Some(Broken { law: self.p.qualified(&self.p.law(l).info), line, call: None, diag: None })
    }

    /// The first call after which `l` is false.
    fn of(&mut self, l: LawId, stretches: &[Stretch]) -> Option<Broken> {
        let set = self.p.law(l).trace()?.1;
        let (traced, before) = (called(self.p, set), start_rules(self.p, set));
        // Follows the calls, for no step says what the store was.
        let mut it = self.fresh.fork();
        for (n, stretch) in stretches.iter().enumerate() {
            if let Some(start) = &stretch.start {
                it.world = start.clone();
            }
            let (mut from, mut at) = (0, 0);
            while let Some(first) = stretch.steps.iter().skip(from).position(|step| traced.contains(&step.rule)) {
                from += first;
                follow(&mut it, stretch.steps.get(at..from).unwrap_or_default());
                at = from;
                let piece = stretch.steps.iter().skip(from).take(TOGETHER);
                let steps: Vec<&Step> = piece.take_while(|step| traced.contains(&step.rule)).collect();
                // Where all of them can be made again from the beginning on, they lead there; else it is a store that was.
                let led = stretch.steps.get(..from).unwrap_or_default();
                let is_led = stretch.at_first && from <= LED && led.iter().all(|step| before.contains(&step.rule));
                let led = is_led.then(|| led.iter().collect());
                if let Some(broken) = self.trace(l, led, &mut it, &steps) {
                    return Some(broken);
                }
                if self.runner.ran_out() {
                    return None;
                }
                from += if steps.len() == TOGETHER { TOGETHER / 2 } else { steps.len() };
            }
            if stretches.get(n + 1).is_some_and(|next| next.start.is_none()) {
                follow(&mut it, stretch.steps.get(at..).unwrap_or_default());
            }
        }
        None
    }

    /// Whether `steps` break `l`, behind the calls `led` from the beginning of the program or in the store that was, which
    /// `it` has.
    fn trace(&mut self, l: LawId, led: Option<Vec<&Step>>, it: &mut Interp<'_>, steps: &[&Step]) -> Option<Broken> {
        let decl = self.p.law(l);
        let name = self.p.qualified(&decl.info);
        let first = *steps.first()?;
        first.stand(&mut it.world);
        let store = it.world.clone();
        let mut rng = Rng::new(seed_for(self.seed, &name, first.line as u64));
        let sets = if decl.others().next().is_none() { 1 } else { SETS };
        for _ in 0..sets {
            let near = usize::try_from(rng.below(steps.len() as u64)).unwrap_or(0);
            let near = if sets == 1 { store.clone() } else { world_of(it.fork(), steps, near) };
            let others = self.sampler.others(l, &near, &mut rng).ok()?;
            let mut case = Case { led: led.clone(), store: &store, steps: steps.to_vec(), others, from: steps.len() };
            let Some(seen) = self.again(l, &case) else { continue };
            // Where it is false before the first of them, what led there broke it.
            let last = if seen.after == 0 {
                led.iter().flatten().next_back().copied()
            } else {
                steps.get(seen.after - 1).copied()
            };
            let last = last.unwrap_or(first);
            case.steps.truncate(seen.after.max(1));
            if let Some(led) = &led {
                let mut breaks = |led: &[&Step]| self.again(l, &Case { led: Some(led.to_vec()), ..case.clone() });
                case.led = Some(fewest(led.clone(), |led| breaks(led).is_some()));
            }
            let mut breaks = |steps: &[&Step]| self.again(l, &Case { steps: steps.to_vec(), ..case.clone() });
            case.steps = fewest(case.steps.clone(), |steps| breaks(steps).is_some());
            let diag = self.again(l, &case).and_then(|seen| seen.diag);
            return Some(Broken { law: name, line: last.line, call: Some(last.call.clone()), diag });
        }
        None
    }

    /// `None`: `l` holds of these calls, or no trace of it begins there.
    fn again(&mut self, l: LawId, case: &Case<'_>) -> Option<Seen> {
        let decl = self.p.law(l);
        let mut time = Time { passes: self.p.is_timed(decl.trace()?.1), now: 0 };
        let (first, last) = (case.led.iter().flatten().chain(&case.steps).next()?, case.steps.last()?);
        let start = match &case.led {
            Some(_) => Start::Reached,
            // A test cannot begin at a time: it lets it pass.
            None if time.passes => Start::Drawn(World { now: 0, ..case.store.clone() }),
            None => Start::Drawn(case.store.clone()),
        };
        let trace = BrokenTrace {
            start,
            seed: 0,
            faults: None,
            prefix: time.calls(case.led.as_deref().unwrap_or_default()),
            steps: time.calls(&case.steps),
            others: decl.others().zip(&case.others).map(|(x, v)| (x.name.to_string(), v.clone())).collect(),
            broke_at: 0,
        };
        let how = match (first.line, last.line) {
            (a, b) if a == b => format!("line {a} of the log"),
            (a, b) => format!("lines {a} to {b} of the log"),
        };
        let found = Found { case: Counterexample::Trace(trace), how: how.clone(), from: case.from };
        let judged = self.runner.again(Check::Law(l), found, Since::Nothing)?;
        let Some(Counterexample::Trace(t)) = judged.found.map(|f| f.case) else { return None };
        // It began in a store that was there: whether calls lead there is no question.
        let diag = judged.check.diag.map(|d| Diag { alternatives: Vec::new(), notes: vec![how], ..d });
        Some(Seen { after: t.broke_at.min(case.steps.len()), diag })
    }
}

fn follow(it: &mut Interp<'_>, steps: &[Step]) {
    for step in steps {
        step.again(it);
    }
}

/// The world that the call at `at` of `steps` was made in, where `it` has the one of the first.
fn world_of(mut it: Interp<'_>, steps: &[&Step], at: usize) -> World {
    for step in steps.iter().take(at) {
        step.again(&mut it);
    }
    if let Some(step) = steps.get(at) {
        step.stand(&mut it.world);
    }
    it.world
}

/// Calls to ask a law of.
#[derive(Clone)]
struct Case<'s> {
    /// The calls that lead there from the beginning; `None`: it begins in `store`.
    led: Option<Vec<&'s Step>>,
    store: &'s World,
    steps: Vec<&'s Step>,
    /// The other parameters of the law.
    others: Vec<Value>,
    /// How many calls there were at first.
    from: usize,
}

/// The time between calls.
struct Time {
    /// The law sees it.
    passes: bool,
    now: i128,
}

impl Time {
    fn calls(&mut self, steps: &[&Step]) -> Vec<Choice> {
        let mut out = Vec::new();
        for step in steps {
            let by = step.now - self.now;
            if self.passes && by > 0 {
                out.push(Choice { registers: Vec::new(), next: Next::Advance(by), order: 0 });
                self.now += by;
            }
            out.push(Choice::calls(Rc::new(Event::call(step.rule, step.args.clone()))));
        }
        out
    }
}
