//! Many laws asked of the same traces: which of them hold as far as anybody looked. One that was never false is a guess
//! and no more; [`crate::Runner::check`] is who judges a law.
//!
//! A law is taken when it asks one thing of every step, or of every state, of its trace. It is asked of the steps that
//! the rules it is asked about made, so one look says of each rule apart whether it breaks the law.

use super::Others;
use super::start::{Drawn, lawful_world, other_params, sets};
use super::verdict::ask;
use crate::scenario::Ctx;
use crate::trace::{Moves, Start, TraceRun, generate, is_close};
use crate::watched::Together;
use spec_lang_engine::watch::{Allowance, Meter};
use spec_lang_engine::{Event, Trace, Value, World};
use spec_lang_ir::laws::{Part, asks_each, of_every_world};
use spec_lang_ir::*;
use spec_lang_types::Checked;
use spec_lang_world::parallel::{RunResult, Tally, decide};
use spec_lang_world::{Config, Rng, Weight, seed_for};
use std::collections::BTreeSet;
use std::ops::Range;
use std::rc::Rc;

/// The traces of all rules that somebody outside may call, and the laws they are held against.
pub struct Survey<'p> {
    program: &'p Checked,
    cfg: Config,
    each: Allowance,
    /// The rules that a trace calls.
    calls: TraceSet,
    /// The laws that say where a trace may start.
    under: Vec<LawId>,
}

/// A law, and the rules whose steps it is asked of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asks {
    pub law: LawId,
    pub of: BTreeSet<RuleId>,
}

/// What the traces said of one law.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Said {
    /// The rules after whose steps it did not hold, or had no answer.
    pub broken_by: BTreeSet<RuleId>,
    /// It did not hold where no rule was called: where a trace begins that calls have led to, or after a deadline.
    pub broken_alone: bool,
    /// The rules whose steps changed something that it reads, and it held.
    pub moved_by: BTreeSet<RuleId>,
}

/// What some traces said of each law, in the order they were asked, and what looking took.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seen {
    pub laws: Vec<Said>,
    pub traces: u32,
    /// How many of them began in a drawn world.
    pub lawful: u32,
    pub steps: u64,
    /// The rules that let a call pass at least once.
    pub accepted: BTreeSet<RuleId>,
}

impl Said {
    pub fn is_broken(&self) -> bool {
        self.broken_alone || !self.broken_by.is_empty()
    }

    pub fn add(&mut self, later: Said) {
        self.broken_by.extend(later.broken_by);
        self.moved_by.extend(later.moved_by);
        self.broken_alone |= later.broken_alone;
    }
}

impl Tally for Seen {
    fn add(&mut self, later: Self) {
        self.laws.resize_with(self.laws.len().max(later.laws.len()), Said::default);
        for (mine, more) in self.laws.iter_mut().zip(later.laws) {
            mine.add(more);
        }
        self.traces += later.traces;
        self.lawful += later.lawful;
        self.steps += later.steps;
        self.accepted.extend(later.accepted);
    }
}

impl std::fmt::Debug for Survey<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Survey").field("cfg", &self.cfg).field("calls", &self.calls).finish_non_exhaustive()
    }
}

/// A law that is asked, made ready once.
struct Ready<'a, 'p> {
    decl: &'p LawDecl,
    of: &'a BTreeSet<RuleId>,
    part: Part,
    reads: BTreeSet<StateId>,
}

impl<'p> Survey<'p> {
    /// Traces that call `rules`. The laws of the program say where they may start, but for those of `guesses`; no run
    /// takes more evaluation steps than `each`.
    pub fn of(
        program: &'p Checked,
        rules: &BTreeSet<RuleId>,
        guesses: &BTreeSet<LawId>,
        cfg: Config,
        each: u64,
    ) -> Self {
        let p = &program.prog;
        let speaks_of_all = |l: &LawId| p.law(*l).given.is_empty() && !guesses.contains(l);
        Survey {
            program,
            cfg,
            each: Allowance { each, ..Allowance::default() },
            calls: TraceSet { rules: rules.iter().copied().collect(), writers: Vec::new() },
            under: of_every_world(p).into_iter().filter(speaks_of_all).collect(),
        }
    }

    /// Whether a law can be asked: it asks one thing, of each step or of each state, of one trace that starts anywhere.
    pub fn takes(p: &Program, law: LawId) -> bool {
        let decl = p.law(law);
        decl.given.is_empty() && matches!(asks_each(p, decl).as_deref(), Some([_]))
    }

    /// What the traces of these numbers say of each of `asked`. The same whatever [`Config::jobs`] is.
    pub fn look(&self, numbers: Range<u32>, asked: &[Asks]) -> Seen {
        let p = &self.program.prog;
        let ready: Vec<Ready<'_, '_>> = asked.iter().filter_map(|a| self.ready(a)).collect();
        if ready.len() < asked.len() || self.calls.rules.is_empty() {
            return Seen::default();
        }
        let moves = Moves::of(p, &self.calls);
        let mut sets: Vec<(&TraceSet, LawId)> = Vec::new();
        for a in asked {
            if let Some((_, set)) = p.law(a.law).trace()
                && !sets.iter().any(|(known, _)| *known == set)
            {
                sets.push((set, a.law));
            }
        }
        let of_each = sets.iter().map(|(_, l)| mentions(p, DeclRef::Law(*l)));
        let mentions = of_each.reduce(Mentions::and).unwrap_or_default();
        let meter = Meter::of(self.each);
        let together = Together::of(false, meter.clone());
        let start = || Ctx::watching(self.program, self.cfg, &together).studied(&mentions);
        let one = |ctx: &mut Ctx<'_>, i: u32| {
            let tally = self.one(ctx, &moves, &ready, numbers.start + i);
            RunResult::<(), Seen> { tally, failure: None, record: None }
        };
        let many = numbers.end.saturating_sub(numbers.start);
        let mut seen = decide(many, self.cfg.jobs, |()| Weight::Failed, start, one).tally;
        seen.laws.resize_with(asked.len(), Said::default);
        seen.steps = meter.spent();
        seen
    }

    /// Which of `laws` of every state are false of one of so many drawn worlds that no law of the program rules out:
    /// what the others say, the types say already, or those laws together.
    pub fn news(&self, laws: &[LawId], worlds: u32) -> Vec<bool> {
        let p = &self.program.prog;
        let together = Together::of(false, Meter::of(self.each));
        let start = || Ctx::watching(self.program, self.cfg, &together);
        let one = |ctx: &mut Ctx<'_>, i: u32| {
            let mut rng = Rng::new(seed_for(self.cfg.seed, "laws#news", u64::from(i)));
            let world = match lawful_world(ctx, &self.under, None, &mut rng) {
                Ok(Ok(Drawn { world, broke_with: None, .. })) => Some(TraceRun::at(world)),
                _ => None,
            };
            let false_of = |law: &LawId, run: &TraceRun| {
                let decl = p.law(*law);
                let others = other_params(ctx, decl, run, &mut Rng::new(u64::from(i)));
                let states = run.trace().states.clone();
                others.is_ok_and(|others| ask(ctx, decl, &[trace(Vec::new(), states)], &others).is_some())
            };
            let tally = News(laws.iter().map(|l| world.as_ref().is_some_and(|run| false_of(l, run))).collect());
            RunResult::<(), News> { tally, failure: None, record: None }
        };
        let mut news = decide(worlds, self.cfg.jobs, |()| Weight::Failed, start, one).tally.0;
        news.resize(laws.len(), false);
        news
    }

    fn ready<'a>(&self, asks: &'a Asks) -> Option<Ready<'a, 'p>> {
        let p = &self.program.prog;
        let decl = p.law(asks.law);
        let [(part, _)] = asks_each(p, decl)?[..] else { return None };
        Some(Ready { decl, of: &asks.of, part, reads: refs::world_reads(p, DeclRef::Law(asks.law)) })
    }

    /// Trace number `i`: an even one starts where calls have led, an odd one in a drawn world that the laws allow. Every
    /// other two are close, as those that the law will be asked of when it stands in the program.
    fn one(&self, ctx: &Ctx<'_>, moves: &Moves, asked: &[Ready<'_, '_>], i: u32) -> Seen {
        let mut rng = Rng::new(seed_for(self.cfg.seed, "laws", u64::from(i)));
        let mut start = Start::Reached;
        if !i.is_multiple_of(2) && !self.cfg.reached_only {
            match lawful_world(ctx, &self.under, None, &mut rng) {
                Ok(Ok(Drawn { world, broke_with: None, .. })) => start = Start::Drawn(world),
                Ok(_) => {}
                // It has no world to start from, and says nothing.
                Err(_) => return Seen::default(),
            }
        }
        let lawful = u32::from(start.drawn().is_some());
        let world = seed_for(self.cfg.seed, "laws#world", u64::from(i));
        let Ok(run) = generate(ctx, &mut rng, moves, start, world, is_close(i)) else { return Seen::default() };
        let whole = run.trace();
        let laws = asked.iter().map(|r| self.said(ctx, r, &run, &whole, &mut rng)).collect();
        let passed = run.steps.iter().filter(|(_, reply)| !is_refusal(reply));
        let accepted = passed.filter_map(|(e, _)| e.rule()).collect();
        Seen { laws, traces: 1, lawful, steps: 0, accepted }
    }

    fn said(&self, ctx: &Ctx<'_>, r: &Ready<'_, '_>, run: &TraceRun, whole: &Trace, rng: &mut Rng) -> Said {
        let mut said = Said::default();
        // A step belongs to the law when one of its rules made it, or nobody called.
        let is_mine = |e: &Event| e.rule().is_none_or(|made| r.of.contains(&made));
        let changes = |i: usize| r.reads.iter().any(|s| differs(&run.worlds[i], &run.worlds[i + 1], *s));
        for _ in 0..sets(r.decl) {
            let Ok(others) = other_params(ctx, r.decl, run, rng) else { return said };
            match r.part {
                Part::Steps => {
                    let mine: Vec<usize> = (0..run.steps.len()).filter(|i| is_mine(&run.steps[*i].0)).collect();
                    let steps = mine.iter().map(|i| whole.steps[*i].clone()).collect();
                    let holds =
                        |steps| ask(ctx, r.decl, &[trace(steps, whole.states[..1].to_vec())], &others).is_none();
                    if holds(steps) {
                        said.moved_by
                            .extend(mine.iter().filter(|i| changes(**i)).filter_map(|i| run.steps[*i].0.rule()));
                        continue;
                    }
                    for i in mine {
                        let by = run.steps[i].0.rule();
                        if !holds(vec![whole.steps[i].clone()]) {
                            said.breaks(by);
                        } else if changes(i) {
                            said.moved_by.extend(by);
                        }
                    }
                }
                Part::States => self.of_states(ctx, r, run, whole, &others, &mut said),
            }
        }
        said
    }

    /// A law over single states, which holds or does not: a trace whose drawn start it rules out does not count.
    fn of_states(
        &self,
        ctx: &Ctx<'_>,
        r: &Ready<'_, '_>,
        run: &TraceRun,
        whole: &Trace,
        others: &Others,
        said: &mut Said,
    ) {
        let holds = |states: Vec<Value>| ask(ctx, r.decl, &[trace(Vec::new(), states)], others).is_none();
        if !holds(whole.states[..1].to_vec()) {
            // A drawn world may have anything there.
            said.broken_alone |= run.start.drawn().is_none();
            return;
        }
        let all = holds(whole.states.clone());
        for (i, (event, _)) in run.steps.iter().enumerate() {
            if !all && !holds(vec![whole.states[i + 1].clone()]) {
                said.breaks(event.rule());
                return;
            }
            if r.reads.iter().any(|s| differs(&run.worlds[i], &run.worlds[i + 1], *s)) {
                said.moved_by.extend(event.rule());
            }
        }
    }
}

/// Of each law whether it was false.
#[derive(Default)]
struct News(Vec<bool>);

impl Tally for News {
    fn add(&mut self, later: News) {
        self.0.resize(self.0.len().max(later.0.len()), false);
        self.0.iter_mut().zip(later.0).for_each(|(was, is)| *was |= is);
    }
}

impl Said {
    fn breaks(&mut self, by: Option<RuleId>) {
        match by {
            Some(rule) => {
                self.broken_by.insert(rule);
            }
            None => self.broken_alone = true,
        }
    }
}

fn trace(steps: Vec<Value>, states: Vec<Value>) -> Value {
    Value::Trace(Rc::new(Trace { steps, states, ..Trace::default() }))
}

fn differs(a: &World, b: &World, s: StateId) -> bool {
    a.states.get(s.index()) != b.states.get(s.index())
}

fn is_refusal(reply: &Value) -> bool {
    matches!(reply, Value::Variant(_, ERR_TAG, held) if matches!(held.first(), Some(Value::Failure(_))))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = "
        state n: Int = 0;
        state m: Int = 0;
        rule up(k: 0..=9) = { n = n + k; }
        rule down(k: 0..=9) = { n = n - k; }
        @guard(k > 9 else Never)
        rule never(k: 0..=9) = { n = 0; }
        rule other() = { m = m + 1; }
        law rises(t: Trace[n]) = t.steps.all(s => s.after.n >= s.before.n);
        law counts(t: Trace[m]) = t.steps.all(s => s.after.m == s.before.m + 1);
        law small(t: Trace[m]) = t.states.all(w => w.m < 12);
        law positive(t: Trace[m]) = t.states.all(w => w.m >= 0);
        law whole(t: Trace[n]) = t.steps.size < 100;
        law inside(t: Trace[n]) = t.steps.all(s => t.steps.size < 2);
    ";

    fn program() -> Checked {
        let texts = vec![("m".into(), "m.slg".into(), SRC.to_string())];
        Checked::typed(spec_lang_ir::load_sources(texts).unwrap_or_else(|f| panic!("{}", f.render()))).unwrap()
    }

    fn rules(p: &Program, names: &[&str]) -> BTreeSet<RuleId> {
        let of = |name: &&str| match p.find_decl(&format!("m.{name}")) {
            Ok(DeclRef::Rule(r)) => r,
            _ => panic!("no rule {name}"),
        };
        names.iter().map(of).collect()
    }

    fn look(jobs: usize) -> (Checked, Seen) {
        let p = program();
        let guesses: BTreeSet<LawId> = (0..4).map(LawId).collect();
        let all = rules(&p.prog, &["up", "down", "never", "other"]);
        let asked: Vec<Asks> = guesses.iter().map(|l| Asks { law: *l, of: all.clone() }).collect();
        let seen = Survey::of(&p, &all, &guesses, Config { jobs, ..Config::default() }, 1_000_000).look(0..60, &asked);
        (p, seen)
    }

    #[test]
    fn a_law_is_broken_by_the_rules_that_break_it() {
        let (p, seen) = look(2);
        let of = |names: &[&str]| rules(&p.prog, names);
        let [rises, counts, small, positive] = &seen.laws[..] else { panic!("four laws") };
        // `down(0)` keeps it, and changes nothing.
        assert_eq!((&rises.broken_by, &rises.moved_by), (&of(&["down"]), &of(&["up"])));
        // Of a rule that leaves `m` as it is, `m + 1` is false too: whoever asks says of which rules.
        assert_eq!(counts.broken_by, of(&["up", "down", "never"]));
        assert_eq!(counts.moved_by, of(&["other"]));
        assert_eq!(small.broken_by, of(&["other"]), "after a dozen of them");
        assert!(!positive.is_broken());
        assert_eq!(seen.accepted, of(&["up", "down", "other"]));
        assert_eq!((seen.traces, seen.lawful), (60, 30));
    }

    /// A drawn world may have any number in `count`, and none that a law of the program rules out.
    #[test]
    fn a_law_is_news_where_no_other_says_it() {
        let source = "
            state count: Int = 0;
            rule other() = { count = count + 1; }
            law small(t: Trace[count]) = t.states.all(w => w.count < 12);
            law positive(t: Trace[count]) = t.states.all(w => w.count >= 0);
            law low(t: Trace[count]) = t.states.all(w => w.count < 9);";
        let texts = vec![("m".into(), "m.slg".into(), source.to_string())];
        let program = spec_lang_ir::load_sources(texts).unwrap_or_else(|f| panic!("{}", f.render()));
        let p = Checked::typed(program).unwrap();
        let news = |guesses: &[u32]| {
            let guesses: BTreeSet<LawId> = guesses.iter().map(|l| LawId(*l)).collect();
            let survey = Survey::of(&p, &rules(&p.prog, &["other"]), &guesses, Config::default(), 1_000_000);
            survey.news(&[LawId(0), LawId(1)], 300)
        };
        assert_eq!(news(&[0, 1, 2]), [true, true]);
        assert_eq!(news(&[0, 1]), [false, true], "what is below 9 is below 12");
    }

    #[test]
    fn it_does_not_depend_on_the_threads() {
        assert_eq!(look(1).1, look(3).1);
    }

    /// Nor one that asks of each step something of the whole: a step is judged by itself.
    #[test]
    fn a_law_of_a_whole_trace_is_not_taken() {
        let p = program();
        let taken: Vec<bool> = (0..6).map(|l| Survey::takes(&p.prog, LawId(l))).collect();
        assert_eq!(taken, [true, true, true, true, false, false]);
    }
}
