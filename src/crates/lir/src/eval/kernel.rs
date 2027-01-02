//! What happens between commits: calls from outside every rule, the queue, the clock, chance (`README.md`, The world). The
//! states and most of what changes them are the program's own (`expand`); here is what no function of it can say: what is
//! a commit, and what comes next.

use super::expr::unsupported;
use super::follows::Follows;
use super::machine::{Env, Halt, Halted, Machine, mismatch, runtime};
use super::show::show;
use super::task::Outside;
use super::value::{Event, Failure, Value};
use crate::node::{Expr, ExprKind};
use crate::program::{Fall, Info, Kernel, TaskRuns, Timer};
use spec_lang_diag::Diag;
use spec_lang_ir::{EngineOp, RuleId, RuleKind, StateId};
use spec_lang_syntax::Span;
use spec_lang_world::Rng;
use spec_lang_world::kept::Kept;
use spec_lang_world::ring;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// How many of the commits of one call may lose a race.
const CONFLICTS: u32 = 5;
/// How much falls due in one advance of a trace: a second and a week in one program would be a law without an end.
const FALLEN: u32 = 100;

/// The fields of `Kernel.counters`, in order.
const COMMITS: usize = 0;
const IDS: usize = 2;
const SEED: usize = 3;
const WORDS: usize = 4;

/// Who evaluates.
#[derive(Debug, Default)]
pub(super) enum Frame<'l> {
    /// The body of a test, the queue, the clock, a trace.
    #[default]
    Outside,
    Rule,
    /// The body of a task: a pass over its run.
    Run(super::task::Strand<'l>),
}

/// What a test makes go wrong: how many of the next calls each hits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Faults {
    pub(super) conflicts: u32,
    pub(super) requests: u32,
    pub(super) replies: u32,
    pub(super) twice: u32,
}

/// One thing that happened in a trace.
#[derive(Debug)]
pub(crate) struct Happened<'l> {
    pub(crate) event: Rc<Event<'l>>,
    pub(crate) reply: Value<'l>,
    pub(crate) at: i128,
    pub(crate) world: Vec<Value<'l>>,
}

/// What a trace adds to a run.
#[derive(Debug, Default)]
pub(crate) struct Traced<'l> {
    pub(crate) log: Vec<Happened<'l>>,
    /// The timers that fire.
    pub(crate) fires: Vec<RuleId>,
    /// Which calls to the outside go wrong; `None`: what a test asked for.
    pub(crate) outside: Option<Outside>,
    /// Deliveries that may come once more.
    pub(crate) again: Vec<Value<'l>>,
}

/// How many of these, the first first, are due when the first is.
fn tied(due: &[Due<'_>]) -> usize {
    due.iter().take_while(|(at, _, _)| Some(at) == due.first().map(|(first, _, _)| first)).count()
}

/// What the evaluator knows of a run beside its world.
#[derive(Debug, Default)]
pub(super) struct Around<'l> {
    pub(super) frame: Frame<'l>,
    pub(super) faults: Faults,
    /// Where an order is drawn from; `None`: nothing overtakes.
    pub(super) order: Option<Rng>,
    pub(super) traced: Option<Traced<'l>>,
    /// What the steps of the trace hold, those that somebody took out of `traced` too.
    pub(super) kept: Kept<Value<'l>, Rc<Event<'l>>, RuleId>,
    /// Those of whose runs and replies the world knows afterwards: the tasks, and the rules with a key.
    pub(super) known: BTreeSet<RuleId>,
    /// The arguments of the last call from outside, defaults filled in.
    pub(super) bound: Option<Vec<Value<'l>>>,
    /// The rule of that call, until its own `@pre` is asked.
    pub(super) owing: Option<RuleId>,
    /// That call stopped at a `@pre` of its own: one that its caller may not make.
    pub(super) unowed: bool,
    /// The run that a call of the test waits for.
    pub(super) awaited: Option<super::task::Awaited<'l>>,
    /// `random.seed(n)` was called.
    pub(super) seeded: bool,
    /// The world is the end of another test's: its seed too.
    pub(super) goes_on: bool,
    /// When each timer was found to be due next, by its number: nobody asks again until that is another time.
    pub(super) rings: BTreeMap<u32, i128>,
}

/// Something that falls due: when, what, and the fields of its variant.
type Due<'l> = (i128, &'l Fall, Rc<Vec<Value<'l>>>);

/// A refusal or a value, as a trace has it.
pub(super) type Reply<'l> = Result<Value<'l>, Rc<Failure<'l>>>;

/// A failure as an answer; anything else goes on up.
pub(super) fn reply<'l>(r: Halted<'l, Value<'l>>) -> Halted<'l, Reply<'l>> {
    match r {
        Ok(v) => Ok(Ok(v)),
        Err(Halt::Fail(f)) => Ok(Err(f)),
        Err(h) => Err(h),
    }
}

impl<'l> Machine<'l> {
    pub(super) fn kernel(&self) -> Option<&'l Kernel> {
        self.lir.kernel.as_ref()
    }

    fn kernel_at(&self, span: Span) -> Halted<'l, &'l Kernel> {
        self.kernel().ok_or_else(|| runtime(span, "an operation of a kernel in a program without one"))
    }

    // ---- calls ----

    /// `r(args)` where a body says so. Inside a rule it joins; from a test it is a commit, and then all it caused happens.
    pub fn call_rule(&mut self, r: RuleId, args: Vec<Option<Value<'l>>>) -> Halted<'l, Value<'l>> {
        let task = self.lir.rule(r).kind == RuleKind::Task;
        match self.around.frame {
            Frame::Rule => self.joined(r, args),
            Frame::Run(_) if task => self.inline(r, args),
            // A start is no step of a trace: what it begins will be.
            Frame::Run(_) if self.kernel().is_some_and(|k| k.runs.iter().any(|t| t.start == r)) => {
                self.outside(r, args)
            }
            Frame::Run(_) => self.outcome(r, args)?.map_err(Halt::Fail),
            Frame::Outside => {
                let given = if task { self.direct(r, args) } else { self.outside(r, args) };
                if matches!(given, Ok(_) | Err(Halt::Fail(_))) {
                    self.settle()?;
                }
                given
            }
        }
    }

    /// A rule by itself: what its call changes, and nothing of what the commit causes.
    pub fn run_rule(&mut self, r: RuleId, args: Vec<Option<Value<'l>>>) -> Halted<'l, Value<'l>> {
        let frame = std::mem::replace(&mut self.around.frame, Frame::Rule);
        let given = self.joined(r, args);
        self.around.frame = frame;
        given
    }

    /// `world`, whose queue or runs somebody changed, with the indices that follow from them; nothing where none follow.
    pub fn indexed(&self, world: Vec<Value<'l>>) -> Option<Vec<Value<'l>>> {
        let Some(index) = self.kernel().and_then(|k| k.index.as_ref()) else { return Some(world) };
        let mut m = self.fork();
        m.world = world;
        m.run_rule(index.again, Vec::new()).ok()?;
        Some(m.world)
    }

    /// `e` as a rule has it: what it calls is part of no commit of its own.
    pub(super) fn as_a_rule(&mut self, env: &mut Env<'l>, e: &'l Expr) -> Halted<'l, Value<'l>> {
        let frame = std::mem::replace(&mut self.around.frame, Frame::Rule);
        let given = self.eval(env, e);
        self.around.frame = frame;
        given
    }

    /// A call from outside every rule: one commit, or nothing at all.
    pub(super) fn outside(&mut self, r: RuleId, args: Vec<Option<Value<'l>>>) -> Halted<'l, Value<'l>> {
        (self.around.bound, self.around.owing, self.around.unowed) = (None, None, false);
        let frame = std::mem::replace(&mut self.around.frame, Frame::Rule);
        let mut lost = 0;
        let given = loop {
            let saved = (self.around.faults.conflicts > 0).then(|| self.saved());
            let given = self.joined(r, args.clone());
            let (Ok(_), Some(saved)) = (&given, saved) else { break given };
            self.back(saved);
            self.around.faults.conflicts -= 1;
            lost += 1;
            if lost == CONFLICTS {
                break Err(Halt::fail("Contended"));
            }
        };
        self.around.frame = frame;
        if given.is_ok() {
            self.committed();
        }
        given
    }

    pub(super) fn committed(&mut self) {
        if let Some(k) = self.kernel() {
            self.count(k, COMMITS, |n| n + 1);
        }
        #[cfg(test)]
        self.index_holds();
    }

    /// Changes a number of `Kernel.counters`; gives what it was.
    fn count(&mut self, k: &Kernel, field: usize, f: impl FnOnce(i128) -> i128) -> i128 {
        let Some(Value::Record(_, fields)) = self.world.get_mut(k.counters.index()) else { return 0 };
        let Some(Value::Int(n)) = Rc::make_mut(fields).get_mut(field) else { return 0 };
        let old = *n;
        *n = f(old);
        old
    }

    /// The step of a trace that a call was.
    pub(super) fn happened(&mut self, rule: RuleId, args: Vec<Value<'l>>, reply: &Reply<'l>) {
        if self.around.traced.is_none() {
            return;
        }
        let result = self.lir.result_type;
        let (tag, v) = match reply {
            Ok(v) => (spec_lang_ir::OK_TAG, v.clone()),
            Err(f) => (spec_lang_ir::ERR_TAG, Value::Failure(f.clone())),
        };
        let (event, reply) = (Rc::new(Event { rule, args }), Value::Variant(result, tag, Rc::new(vec![v])));
        self.keeps(&event, &reply);
        let step = Happened { event, reply, at: self.now(), world: self.seen() };
        if let Some(traced) = &mut self.around.traced {
            traced.log.push(step);
        }
    }

    /// [`Self::outside`] of a rule of the program, with its step.
    pub(super) fn outcome(&mut self, r: RuleId, args: Vec<Option<Value<'l>>>) -> Halted<'l, Reply<'l>> {
        let given = self.outside(r, args);
        let given = self.while_running(r, given)?;
        // One whose argument failed is no call, and a default is an argument.
        let Some(mut bound) = self.around.bound.take() else { return Ok(given) };
        let r = self.lir.rule(r).on_behalf.map_or(r, |of| {
            bound.drain(..bound.len().min(1));
            of
        });
        self.happened(r, bound, &given);
        Ok(given)
    }

    fn while_running(&mut self, r: RuleId, given: Halted<'l, Value<'l>>) -> Halted<'l, Reply<'l>> {
        let noted = |d: Box<Diag>, args: Vec<Value<'l>>, lir| {
            let call = show(lir, &Value::Event(Rc::new(Event { rule: r, args })));
            Box::new(d.with_note(format!("while running {call}")))
        };
        reply(given).map_err(|h| {
            let args = self.around.bound.clone().unwrap_or_default();
            match h {
                Halt::Fatal(d) => Halt::Fatal(noted(d, args, self.lir)),
                Halt::Blocked(d) => Halt::Blocked(noted(d, args, self.lir)),
                Halt::Check(d) => Halt::Check(noted(d, args, self.lir)),
                h => h,
            }
        })
    }

    /// A start from outside every rule; its step, when a kept reply answers it or it is refused.
    pub(super) fn begin(&mut self, t: &'l TaskRuns, args: Vec<Option<Value<'l>>>) -> Halted<'l, Reply<'l>> {
        let given = self.outside(t.start, args);
        let given = self.while_running(t.task, given)?;
        let Some(bound) = self.around.bound.take() else { return Ok(given) };
        match &given {
            Ok(Value::Variant(_, super::task::KNOWN, v)) => {
                let known = Ok(v.first().cloned().unwrap_or(Value::Unit));
                self.happened(t.task, bound, &known);
            }
            Ok(_) => {}
            Err(_) => self.happened(t.task, bound, &given),
        }
        Ok(given)
    }

    // ---- the queue ----

    /// One of `n`: the first, unless an order is drawn.
    pub(super) fn pick(&mut self, n: usize) -> usize {
        match &mut self.around.order {
            Some(rng) if n > 1 => usize::try_from(rng.below(n as u64)).unwrap_or(0),
            _ => 0,
        }
    }

    /// What may run now.
    pub(crate) fn ready(&mut self) -> Halted<'l, Rc<Vec<Value<'l>>>> {
        let Some(k) = self.kernel() else { return Ok(Rc::default()) };
        self.list(k.ready)
    }

    fn list(&mut self, f: spec_lang_ir::FnId) -> Halted<'l, Rc<Vec<Value<'l>>>> {
        match self.call_fn(f, Vec::new())? {
            Value::List(xs) => Ok(xs),
            _ => Err(runtime(self.lir.func(f).info.span, "the kernel's function gave no List")),
        }
    }

    /// Runs one of what is [`Self::ready`].
    pub(crate) fn perform(&mut self, turn: &Value<'l>) -> Halted<'l, ()> {
        let Some(k) = self.kernel() else { return Ok(()) };
        let Value::Variant(_, tag, of) = turn else { return Ok(()) };
        if *tag == 0 {
            let queued = self.joined(k.take, of.iter().cloned().map(Some).collect())?;
            self.made(&queued);
            return self.deliver(&queued);
        }
        match (k.runs.get(*tag as usize - 1), of.get(1)) {
            (Some(t), Some(key)) => self.advance_run(t, key.clone()),
            _ => Ok(()),
        }
    }

    /// Calls whoever an item of the queue waits for. When it refuses, the delivery was made all the same.
    pub(crate) fn deliver(&mut self, queued: &Value<'l>) -> Halted<'l, ()> {
        let Some(k) = self.kernel() else { return Ok(()) };
        let Value::Record(_, fields) = queued else { return Ok(()) };
        let Some(Value::Variant(_, tag, given)) = fields.get(1) else { return Ok(()) };
        let Some(wait) = k.waits.get(*tag as usize) else { return Ok(()) };
        let mut given = given.iter().cloned();
        let args = wait.given.iter().map(|is| if *is { given.next() } else { None }).collect();
        match k.runs.iter().find(|t| t.task == wait.rule) {
            Some(t) => self.begin(t, args)?,
            None => self.outcome(wait.rule, args)?,
        }
        .ok();
        Ok(())
    }

    /// The tasks that have a run under way: one that has not ended, whether it sleeps or not.
    pub(crate) fn under_way(&self) -> impl Iterator<Item = RuleId> {
        // A table without keys of the program has no run that has ended.
        let living = |t: &TaskRuns| self.world.get(t.live.unwrap_or(t.runs).index());
        let any = move |t: &&TaskRuns| matches!(living(t), Some(Value::Map(runs)) if !runs.is_empty());
        self.kernel().into_iter().flat_map(|k| &k.runs).filter(any).map(|t| t.task)
    }

    // ---- time ----

    pub(crate) fn now(&self) -> i128 {
        match self.kernel().and_then(|k| self.world.get(k.now.index())) {
            Some(Value::Time(n)) => *n,
            _ => 0,
        }
    }

    fn set_now(&mut self, k: &Kernel, t: i128) {
        if let Some(now) = self.world.get_mut(k.now.index()) {
            *now = Value::Time(t);
        }
    }

    /// What falls due, the first first, but for the timers that do not fire: when, and what.
    fn due(&mut self, k: &'l Kernel) -> Halted<'l, Vec<Due<'l>>> {
        let mut out = Vec::new();
        for d in &*self.list(k.due)? {
            let Value::Record(_, of) = d else { continue };
            let [Value::Time(at), Value::Variant(_, tag, args)] = &of[..] else { continue };
            let Some(fall) = k.falls.get(*tag as usize) else { continue };
            if let Fall::Timer(i) = fall {
                let timer = &k.timers[*i as usize];
                if self.around.traced.as_ref().is_some_and(|traced| !traced.fires.contains(&timer.rule)) {
                    continue;
                }
                let from = self.now().min(at.saturating_sub(1));
                self.is_due_at(*i, timer, from, *at)?;
            }
            out.push((*at, fall, args.clone()));
        }
        Ok(out)
    }

    /// On the way there `from` some time it is still due then: a `fn` that counts from when it is asked, or that leaves out a
    /// time, would ring at another one wherever it is asked again.
    fn is_due_at(&mut self, number: u32, timer: &'l Timer, from: i128, at: i128) -> Halted<'l, ()> {
        if timer.next.is_none() || self.around.rings.get(&number) == Some(&at) {
            return Ok(());
        }
        let is_own = timer.next.as_ref().is_some_and(|next| match &next.kind {
            ExprKind::CallFn { func, .. } => !self.lir.is_of_a_library(&self.lir.func(*func).info),
            _ => true,
        });
        for later in ring::again(from, at, is_own) {
            let Some((again, info)) = self.next_after(timer, later)?.filter(|(again, _)| *again != at) else {
                continue;
            };
            let [at, late, again] = [at, later, again].map(|t| show(self.lir, &Value::Time(t)));
            let what = format!("`{}` gave {at} as the next time, and {again} after {late}", info.name);
            return Err(Diag::error("E-CLAIM-NEXT", info.span, what).with_note(ring::ONE_TIME).into());
        }
        self.around.rings.insert(number, at);
        Ok(())
    }

    /// A timer that rings at `at` is due again later, or it would ring for ever, and at one time. That is asked before it
    /// does anything.
    fn goes_on_after(&mut self, number: u32, timer: &'l Timer, at: i128) -> Halted<'l, ()> {
        let Some((next, info)) = self.next_after(timer, at)? else { return Ok(()) };
        if next > at {
            return self.is_due_at(number, timer, at, next);
        }
        let [next, after] = [next, at].map(|t| show(self.lir, &Value::Time(t)));
        Err(runtime(info.span, format!("`{}` gave {next} as the next time after {after}: it is not later", info.name)))
    }

    /// What the `fn` of a timer says of a time, and who says it; nothing of a timer of core.
    fn next_after(&mut self, timer: &'l Timer, after: i128) -> Halted<'l, Option<(i128, &'l Info)>> {
        let Some(next) = &timer.next else { return Ok(None) };
        let mut env = Env::default();
        env.push("after", Value::Time(after));
        match (self.eval(&mut env, next)?, &next.kind) {
            (Value::Time(t), ExprKind::CallFn { func, .. }) => Ok(Some((t, &self.lir.func(*func).info))),
            _ => Err(mismatch(next.span, "a timer is due at a time that a call gives")),
        }
    }

    /// The same, without what each of them holds.
    pub(super) fn falls(&mut self) -> Halted<'l, Vec<(i128, Fall)>> {
        let Some(k) = self.kernel() else { return Ok(Vec::new()) };
        Ok(self.due(k)?.into_iter().map(|(at, fall, _)| (at, *fall)).collect())
    }

    fn fall(&mut self, k: &'l Kernel, (at, fall, args): Due<'l>) -> Halted<'l, ()> {
        self.set_now(k, self.now().max(at));
        match fall {
            Fall::Timer(i) => {
                let timer = &k.timers[*i as usize];
                self.goes_on_after(*i, timer, at)?;
                self.joined(timer.fired, Vec::new())?;
                self.begins(timer.rule, &[]);
                if let Some(t) = k.runs.iter().find(|t| t.task == timer.rule) {
                    self.begin(t, vec![None; self.lir.rule(timer.rule).params.len()])?.ok();
                } else {
                    self.fire(timer.rule)?;
                }
            }
            Fall::Deadline(rule) => {
                let args: Vec<Value<'l>> = args.to_vec();
                self.joined(*rule, args.iter().cloned().map(Some).collect())?;
                self.committed();
                self.begins(*rule, &args);
                self.happened(*rule, args, &Ok(Value::Unit));
            }
            Fall::Wake(i) => {
                let key = args.get(1).cloned();
                self.joined(k.runs[*i as usize].wake, vec![key])?;
            }
        }
        Ok(())
    }

    /// Does the first thing that is due. Of several at one time a test takes the first in the source: it has one story.
    /// A trace has all of them.
    fn first_due(&mut self, k: &'l Kernel, mut due: Vec<Due<'l>>) -> Halted<'l, ()> {
        if due.is_empty() {
            return Ok(());
        }
        let n = if self.around.traced.is_some() { self.pick(tied(&due)) } else { 0 };
        self.fall(k, due.swap_remove(n))
    }

    /// The same, of several at one time the first in the source: nothing is drawn.
    pub(super) fn next_due(&mut self) -> Halted<'l, ()> {
        let Some(k) = self.kernel() else { return Ok(()) };
        let mut due = self.due(k)?;
        if due.is_empty() { Ok(()) } else { self.fall(k, due.swap_remove(0)) }
    }

    /// Whether a run goes on at a time that is still to come.
    pub(super) fn is_a_run_asleep(&mut self) -> Halted<'l, bool> {
        let Some(k) = self.kernel() else { return Ok(false) };
        Ok(self.due(k)?.iter().any(|(_, fall, _)| matches!(fall, Fall::Wake(_))))
    }

    /// When things are due next, and how many, all at one time.
    pub(super) fn due_next(&mut self) -> Halted<'l, Option<(i128, u32)>> {
        let Some(k) = self.kernel() else { return Ok(None) };
        let due = self.due(k)?;
        Ok(due.first().map(|(at, ..)| (*at, u32::try_from(tied(&due)).unwrap_or(u32::MAX))))
    }

    /// The n-th of them happens: what else is due waits, and so does what this one causes. `false`: it is not there.
    pub(super) fn falls_due(&mut self, n: usize) -> Halted<'l, bool> {
        let Some(k) = self.kernel() else { return Ok(false) };
        let mut due = self.due(k)?;
        if n >= tied(&due) {
            return Ok(false);
        }
        self.fall(k, due.swap_remove(n)).map(|()| true)
    }

    /// The rule of a timer. It is no step of a trace when it changed nothing, refused nothing and made nothing run.
    fn fire(&mut self, r: RuleId) -> Halted<'l, ()> {
        let before = if self.around.traced.is_some() { Some((self.seen(), self.ready()?.len())) } else { None };
        let steps = self.around.traced.as_ref().map_or(0, |t| t.log.len());
        // Each parameter takes its default.
        let given = self.outcome(r, vec![None; self.lir.rule(r).params.len()])?;
        if given.is_ok()
            && let Some((seen, ready)) = before
            && seen == self.seen()
            && ready == self.ready()?.len()
            && let Some(traced) = &mut self.around.traced
        {
            traced.log.truncate(steps);
            self.around.kept.drops_last();
        }
        Ok(())
    }

    pub(crate) fn advance(&mut self, d: i128, span: Span) -> Halted<'l, ()> {
        let k = self.kernel_at(span)?;
        if d < 0 {
            return Err(
                Diag::error("E-CLAIM", span, "time does not go back: `clock.advance` of less than nothing").into()
            );
        }
        let target = self.now().checked_add(d).ok_or_else(|| runtime(span, "the time leaves 128 bits"))?;
        let mut fell = 0;
        loop {
            let due = self.due(k)?;
            if due.first().is_none_or(|(at, _, _)| *at > target) {
                break;
            }
            self.first_due(k, due)?;
            self.settle()?;
            fell += 1;
            if self.around.traced.is_some() && fell == FALLEN {
                return Ok(());
            }
        }
        self.set_time(k, target)
    }

    fn set_time(&mut self, k: &'l Kernel, t: i128) -> Halted<'l, ()> {
        self.joined(k.set, vec![Some(Value::Time(t))]).map(|_| ())
    }

    fn drain(&mut self, span: Span) -> Halted<'l, ()> {
        let k = self.kernel_at(span)?;
        let mut call = Follows::default();
        self.settle_after(&mut call)?;
        loop {
            let mut due = self.due(k)?;
            if !due.iter().any(|(_, f, _)| matches!(f, Fall::Wake(_))) {
                break;
            }
            due.retain(|(_, f, _)| !matches!(f, Fall::Timer(_)));
            self.counts(&mut call)?;
            self.first_due(k, due)?;
            self.settle_after(&mut call)?;
        }
        self.set_time(k, self.now())
    }

    // ---- chance ----

    /// The seed of a world that no other hands one on.
    pub(super) fn seed(&mut self, seed: u64) {
        let Some(k) = self.kernel().filter(|_| !self.around.goes_on) else { return };
        self.count(k, SEED, |_| i128::from(seed));
        if !self.around.seeded {
            self.count(k, WORDS, |_| i128::from(seed));
        }
    }

    /// What is drawn from here on begins at `seed`, and identities are counted from `ids`.
    pub(super) fn chance_from(&mut self, seed: u64, ids: u64) {
        if let Some(k) = self.kernel() {
            self.count(k, WORDS, |_| i128::from(seed));
            self.count(k, IDS, |_| i128::from(ids));
        }
    }

    /// How many identities were made.
    pub(super) fn ids(&mut self) -> u64 {
        self.kernel().map_or(0, |k| u64::try_from(self.count(k, IDS, |n| n)).unwrap_or(0))
    }

    fn word(&mut self, k: &Kernel) -> u64 {
        const NEXT: u64 = 0x9E37_79B9_7F4A_7C15;
        let state =
            u64::try_from(self.count(k, WORDS, |w| i128::from(u64::try_from(w).unwrap_or(0).wrapping_add(NEXT))));
        Rng::new(state.unwrap_or(0)).next_u64()
    }

    fn two_words(&mut self, k: &Kernel) -> u128 {
        let high = u128::from(self.word(k));
        high << 64 | u128::from(self.word(k))
    }

    fn chance(&mut self, op: EngineOp, args: &[Value<'l>], span: Span) -> Halted<'l, Value<'l>> {
        let k = self.kernel_at(span)?;
        Ok(match (op, args) {
            (EngineOp::IdFresh, _) => {
                let n = self.count(k, IDS, |n| n + 1);
                if n >= 1 << 32 {
                    return Err(runtime(span, "2^32 fresh ids were taken"));
                }
                let low = self.count(k, SEED, |s| s) & 0xFFFF_FFFF;
                Value::Id((1 << 32) + (((n ^ low) * 0x9E37_79B1) & 0xFFFF_FFFF))
            }
            (EngineOp::RandomInt, [Value::Range(of)]) if let Some((lo, end)) = of.whole() => {
                let hi = if of.inclusive { end } else { end.wrapping_sub(1) };
                if hi < lo || !of.inclusive && hi == i128::MAX {
                    return Err(Diag::error("E-CLAIM", span, "a number of an empty range").into());
                }
                let r = self.two_words(k);
                let r = hi.abs_diff(lo).checked_add(1).map_or(r, |span| r % span);
                Value::Int(lo.wrapping_add_unsigned(r))
            }
            (EngineOp::RandomToken, _) => Value::Token(format!("{:032x}", self.two_words(k)).into()),
            _ => return Err(mismatch(span, format!("`{}` of other arguments", op.symbol()))),
        })
    }

    // ---- nodes ----

    /// `Engine`.
    pub(super) fn kernel_node(&mut self, env: &mut Env<'l>, e: &'l Expr) -> Halted<'l, Value<'l>> {
        let ExprKind::Engine { op, args } = &e.kind else { return Err(unsupported(e)) };
        let args = self.eval_all(env, args)?;
        let count = |v: &Value<'l>| match v {
            Value::Int(n) => u32::try_from(*n)
                .map_err(|_| Diag::error("E-CLAIM", e.span, format!("`{}` counts from 0", op.symbol())).into()),
            _ => Err(mismatch(e.span, "a count is an Int")),
        };
        match (op, &args[..]) {
            (EngineOp::IdFresh | EngineOp::RandomInt | EngineOp::RandomToken, _) => {
                return self.chance(*op, &args, e.span);
            }
            (EngineOp::RunAttempt, _) => return self.fact_of_the_run(0, e.span),
            (EngineOp::RunDue, _) => return self.fact_of_the_run(1, e.span),
            (EngineOp::RunKey, _) => return self.fact_of_the_run(2, e.span),
            (EngineOp::ClockAt, [Value::Time(t)]) => {
                let k = self.kernel_at(e.span)?;
                if *t < 0 {
                    return Err(Diag::error("E-CLAIM", e.span, "a time before the world began").into());
                }
                self.set_time(k, *t)?;
            }
            (EngineOp::ClockAdvance, [Value::Time(d)]) => self.advance(*d, e.span)?,
            (EngineOp::TasksDrain, _) => self.drain(e.span)?,
            (EngineOp::RandomSeed, [Value::Int(n)]) => {
                let k = self.kernel_at(e.span)?;
                self.count(k, WORDS, |_| n & i128::from(u64::MAX));
                self.around.seeded = true;
            }
            (EngineOp::StoreConflict, [n]) => self.around.faults.conflicts += count(n)?,
            (EngineOp::NetDuplicate, [n]) => self.around.faults.twice += count(n)?,
            (EngineOp::NetDrop, [n, Value::Variant(_, leg, _)]) => {
                let faults = &mut self.around.faults;
                *(if *leg == 0 { &mut faults.replies } else { &mut faults.requests }) += count(n)?;
            }
            // Nothing is under way between two steps of a test but runs that sleep, and those lose nothing.
            (EngineOp::Crash, _) => {}
            _ => return Err(unsupported(e)),
        }
        Ok(Value::Unit)
    }

    /// The states that a program can see.
    pub(super) fn seen(&self) -> Vec<Value<'l>> {
        super::run::seen(self.lir, &self.world)
    }

    /// A state was written from outside every rule: each place of a flow in it takes its variant now.
    pub(super) fn placed(&mut self, state: StateId) -> Halted<'l, ()> {
        for s in self.kernel().iter().flat_map(|k| &k.since).filter(|s| s.state == state) {
            let value = self.world.get(state.index()).cloned();
            let since = self.call_fn(s.stays, vec![value, Some(Value::Time(self.now()))])?;
            self.set_state(s.since, since);
        }
        Ok(())
    }

    fn set_state(&mut self, s: StateId, v: Value<'l>) {
        if let Some(slot) = self.world.get_mut(s.index()) {
            *slot = v;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::run::Ctx;
    use spec_lang_types::Checked;
    use spec_lang_world::Config;

    /// What is asked again after it was refused is refused again.
    #[test]
    fn a_timer_that_is_due_at_no_one_time_never_is() {
        let src =
            "@allows(on) note later(d: Time) = next_later; fn next_later(after: Time, d: Time) -> Time = after + d;
            state n: Int = 0; @on(later(2s)) rule up() = { n = n + 1; }";
        let prog = spec_lang_ir::load_sources(vec![("m".into(), "m.slg".into(), src.into())]).unwrap();
        let lir = crate::lower(&Checked::typed(prog).unwrap()).unwrap();
        let mut m = Ctx::new(&lir, Config::default(), None).machine().unwrap();
        for time in 1..=2 {
            let Err(Halt::Check(d) | Halt::Fatal(d)) = m.falls() else { panic!("{time}: it is due") };
            assert_eq!(d.code, "E-CLAIM-NEXT", "{time}");
        }
    }
}
