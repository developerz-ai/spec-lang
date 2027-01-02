//! What happens in a trace: from its start, one choice after another (`README.md`, Traces).

use super::close::{Close, moment};
use super::generate::{Draw, value};
use super::kernel::{Happened, Traced};
use super::machine::{Halted, Machine};
use super::owned;
use super::pair::{Chances, Pair};
use super::reach::Around;
use super::run::{Ctx, halt_diag};
use super::task::Outside;
use super::value::{Event, Tail, Value};
use crate::node::ExprKind;
use crate::program::{Given, Law, StateRole, TypeDef};
use crate::ty::LTy;
use spec_lang_diag::{Diag, Severity};
use spec_lang_ir::{EngineOp, Mentions, RuleId, StateId};
use spec_lang_syntax::Span;
use spec_lang_world::choice::{self, Kind, View};
use spec_lang_world::{Rng, seed_for};
use std::rc::Rc;

/// How much of what waits runs after each call that leads to a start.
const SETTLED: u32 = 100;

/// What a trace starts from.
pub(super) enum Start<'l> {
    /// The initial world, and the calls of the law's start rules that lead on from it.
    Reached,
    /// This drawn world.
    Drawn(Vec<Value<'l>>),
    /// The world of the law's `@given`.
    Given,
}

/// One thing that happens next, and where the numbers begin that say which of several comes first while it does.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Choice<'l> {
    pub(super) next: Next<'l>,
    pub(super) order: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Next<'l> {
    Call(Event<'l>),
    /// The n-th of the things that wait runs.
    Ready(u32),
    /// The n-th delivery that was made comes once more.
    Again(u32),
    /// The n-th of the things that are due next happens, at its time, and nothing that it causes.
    Due(u32),
    /// So much time passes, and what falls due happens on the way with all it causes.
    Advance(i128),
    Crash,
}

/// One executed trace.
pub(super) struct TraceRun<'l> {
    /// It started from a drawn lawful world, not from the initial one.
    pub(super) lawful_start: bool,
    /// The world it started from.
    pub(super) start: Vec<Value<'l>>,
    /// When that was, in nanoseconds since the world began.
    pub(super) begins: i128,
    pub(super) steps: Vec<Happened<'l>>,
    /// What made them, each with how many there were after it, where another run is beside this one.
    pub(super) choices: Vec<(Choice<'l>, usize)>,
    /// What comes after the last step, where the law asks for it.
    pub(super) tail: Tail<'l>,
    /// Why what came after the last step has no reply. The steps before it are a trace all the same.
    pub(super) stopped: Option<Diag>,
}

impl<'l> TraceRun<'l> {
    /// A trace without steps, from a drawn world.
    pub(super) fn at(start: Vec<Value<'l>>) -> Self {
        TraceRun { lawful_start: true, ..Self::from(start, 0) }
    }

    /// A trace without steps, from a world that calls led to.
    pub(super) fn from(start: Vec<Value<'l>>, begins: i128) -> Self {
        let (steps, choices) = (Vec::new(), Vec::new());
        TraceRun { lawful_start: false, start, begins, steps, choices, tail: Tail::default(), stopped: None }
    }

    /// The start world, then the world after each step, each with its time.
    pub(super) fn worlds(&self) -> impl Iterator<Item = (&Vec<Value<'l>>, i128)> {
        std::iter::once((&self.start, self.begins)).chain(self.steps.iter().map(|s| (&s.world, s.at)))
    }
}

/// Trace `i` of a law, from `start`, and the run beside it where the law compares two.
pub(super) fn generate<'l>(
    ctx: &Ctx<'l>,
    rng: &mut Rng,
    law: &'l Law,
    i: u32,
    start: Start<'l>,
) -> Result<(TraceRun<'l>, Option<Pair<'l>>), Diag> {
    let stopped = |h| halt_diag(h, ctx.lir);
    let lawful_start = matches!(start, Start::Drawn(_));
    let seed = seed_for(ctx.cfg.seed, &format!("{}#world", law.info.qualified), u64::from(i));
    let mut m = begun(ctx, law, seed)?;
    match start {
        // What is under way there goes on in the trace.
        Start::Given => {}
        Start::Drawn(world) => m.stand(world).map_err(stopped)?,
        Start::Reached => lead(ctx, &mut m, rng, law)?,
    }
    m.watches(law, ctx.cfg.kept);
    let mut run = TraceRun { lawful_start, ..TraceRun::from(m.seen(), m.now()) };
    let mut compared = law.beside.map(|_| (m.fork(), Chances::at(&mut m, seed)));
    // What a law asks of the time after a trace is asked of a short one too.
    let most = u64::from(ctx.cfg.steps);
    let steps = if law.ahead { rng.below(most + 1) } else { most };
    let mut close = Close::draw(law, i, rng);
    for _ in 0..steps {
        if m.steps_made() >= choice::LONG {
            break;
        }
        match goes(ctx, &mut m, rng, law, close.as_mut(), compared.as_mut().map(|(_, chances)| chances)) {
            Ok(Some((choice, true))) if law.beside.is_some() => run.choices.push((choice, m.steps_made())),
            Ok(Some(_)) => {}
            Ok(None) => break,
            Err(d) => {
                run.stopped = Some(d);
                break;
            }
        }
    }
    run.steps = m.around.traced.take().unwrap_or_default().log;
    run.look_ahead(ctx, &mut m, law);
    let pair = compared.map(|(m, chances)| Pair::draw(ctx, rng, law, &run, m, chances)).transpose()?;
    Ok((run, pair))
}

/// A machine for a trace of `law` whose chance is `seed`: in the world of its `@given`, or in the initial one.
pub(super) fn begun<'l>(ctx: &Ctx<'l>, law: &Law, seed: u64) -> Result<Machine<'l>, Diag> {
    let mut m = if law.given.is_empty() { ctx.machine()? } else { ctx.at_the_given()? };
    let is_seed = |g: &Given| matches!(g, Given::Do(call) if matches!(call.kind, ExprKind::Engine { op: EngineOp::RandomSeed, .. }));
    m.around.seeded = law.given.iter().any(is_seed);
    m.seed(seed);
    m.around.traced = Some(Traced::default());
    m.keeps_steps(ctx.cfg.kept);
    Ok(m)
}

/// Leads `m` to where a trace starts: what up to `prefix` random calls make of the initial world, with nothing under way.
pub(super) fn lead<'l>(ctx: &Ctx<'l>, m: &mut Machine<'l>, rng: &mut Rng, law: &'l Law) -> Result<(), Diag> {
    let stopped = |h| halt_diag(h, ctx.lir);
    let calls = rng.below(u64::from(ctx.cfg.prefix) + 1);
    // Where every rule of the modules reaches a foreign body, the initial world is the one that is known to be reached.
    for _ in 0..if law.start_rules.is_empty() { 0 } else { calls } {
        let rules = owned::callable(ctx.lir, &law.start_rules, &m.world);
        if rules.is_empty() {
            break;
        }
        let event = random_event(ctx, m, rng, &rules, &law.mentions, None)?;
        registers(ctx, m, rng, &law.mentions)?;
        drawing(m, rng, |m| {
            m.chooses();
            m.happens(&event)?;
            m.steps_fit()?;
            for _ in 0..SETTLED {
                let ready = m.ready()?;
                if ready.is_empty() {
                    break;
                }
                let n = m.pick(ready.len());
                m.chooses();
                m.perform(&ready[n])?;
                m.steps_fit()?;
            }
            Ok(())
        })
        .map_err(stopped)?;
    }
    m.forget().map_err(stopped)
}

/// Runs `f` with the trace's own stream for every order that it draws.
pub(super) fn drawing<'l, T>(
    m: &mut Machine<'l>,
    rng: &mut Rng,
    f: impl FnOnce(&mut Machine<'l>) -> Halted<'l, T>,
) -> Halted<'l, T> {
    m.around.order = Some(rng.clone());
    let given = f(m);
    if let Some(after) = m.around.order.take() {
        *rng = after;
    }
    given
}

/// One choice, and whether it was possible; `None` when nothing can happen. `chances` where the run is compared with
/// another.
fn goes<'l>(
    ctx: &Ctx<'l>,
    m: &mut Machine<'l>,
    rng: &mut Rng,
    law: &'l Law,
    close: Option<&mut Close<'l>>,
    chances: Option<&mut Chances>,
) -> Result<Option<(Choice<'l>, bool)>, Diag> {
    let Some(next) = next(ctx, m, rng, law, close)? else { return Ok(None) };
    let choice = Choice { next, order: rng.state() };
    let done = drawing(m, rng, |m| match chances {
        Some(chances) => chances.step(m, &choice, law.info.span),
        None => m.does(&choice.next, law.info.span),
    });
    Ok(Some((choice, done.map_err(|h| halt_diag(h, ctx.lir))?)))
}

/// What happens next, in a `close` trace or in any other; `None` when nothing can.
pub(super) fn next<'l>(
    ctx: &Ctx<'l>,
    m: &mut Machine<'l>,
    rng: &mut Rng,
    law: &'l Law,
    close: Option<&mut Close<'l>>,
) -> Result<Option<Next<'l>>, Diag> {
    let stopped = |h| halt_diag(h, ctx.lir);
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    let ready = m.ready().map_err(stopped)?.len();
    let rules = close.as_ref().map_or(&law.traced, |close| &close.rules);
    let rules = owned::callable(ctx.lir, rules, &m.world).into_owned();
    let view = View {
        calls: !rules.is_empty(),
        ready: count(ready),
        timed: law.timed && !(law.prompt && ready > 0),
        again: count(m.again().len()),
        crash: law.crash,
    };
    let Some(kind) = choice::draw(rng, &view) else { return Ok(None) };
    Ok(Some(match kind {
        Kind::Call => {
            let event = random_event(ctx, m, rng, &rules, &law.mentions, close)?;
            registers(ctx, m, rng, &law.mentions)?;
            Next::Call(event)
        }
        Kind::Ready(n) => Next::Ready(n),
        Kind::Again(n) => Next::Again(n),
        Kind::Crash => Next::Crash,
        Kind::Advance => {
            let goes_near = close.is_some() && rng.chance(3, 4);
            let near = if goes_near { moment(ctx, m, rng).map_err(stopped)? } else { None };
            match (near, m.due_next().map_err(stopped)?) {
                (Some(next), _) => next,
                // It happens alone, so that a call may come before the next, or time passes for any length.
                (None, Some((_, due))) if rng.below(2) == 0 => Next::Due(choice::one_of(rng, due)),
                (None, _) => Next::Advance(choice::length(rng, &ctx.lir.durations).max(1)),
            }
        }
    }))
}

/// A call of one of the rules, each of which can be called in the world as it is ([`owned::callable`]), its arguments
/// drawn among what the world holds; in a `close` trace it is about what this one is about.
pub(super) fn random_event<'l>(
    ctx: &Ctx<'l>,
    m: &mut Machine<'l>,
    rng: &mut Rng,
    rules: &[RuleId],
    mentions: &'l Mentions,
    mut close: Option<&mut Close<'l>>,
) -> Result<Event<'l>, Diag> {
    let Some(&rule) = rng.pick(rules) else {
        return Err(Diag::new(Severity::Error, "E-GEN", "a trace with no rules"));
    };
    let world = m.seen();
    let mut owned = owned::draw(ctx.lir, rule, &world, rng);
    if let Some(close) = &mut close {
        close.looks(&world, rng);
    }
    let mut draw = Draw::new(rng, Around::world(&world), mentions);
    let mut args = Vec::new();
    for (i, p) in ctx.lir.rule(rule).params.iter().enumerate() {
        let about = |draw: &mut Draw<'_, 'l>| close.as_ref()?.argument(rule, i, draw);
        args.push(match owned.remove(&i).or_else(|| about(&mut draw)) {
            Some(v) => v,
            None => value(m, &mut draw, &p.labels, &p.check).map_err(|e| e.into_diag(ctx.lir.rule(rule).info.span))?,
        });
    }
    Ok(Event { rule, args })
}

/// What the devices may have changed before a call: of each register that can be read, every other time, any word.
pub(super) fn registers<'l>(
    ctx: &Ctx<'l>,
    m: &mut Machine<'l>,
    rng: &mut Rng,
    mentions: &'l Mentions,
) -> Result<(), Diag> {
    if ctx.lir.devices.is_empty() {
        return Ok(());
    }
    let world = m.seen();
    let mut draw = Draw::new(rng, Around::world(&world), mentions);
    for d in &ctx.lir.devices {
        let state = ctx.lir.state(d.registers);
        let LTy::Named(ty) = state.ty else { continue };
        let TypeDef::Record { fields } = &ctx.lir.ty(ty).def else { continue };
        for i in &d.readable {
            if !draw.keeps() {
                continue;
            }
            let field = &fields[*i as usize];
            let v = value(m, &mut draw, &field.labels, &field.check).map_err(|e| e.into_diag(state.info.span))?;
            if let Value::Record(_, registers) = &mut m.world[d.registers.index()] {
                Rc::make_mut(registers)[*i as usize] = v;
            }
        }
    }
    Ok(())
}

impl<'l> Machine<'l> {
    /// From here on what happens is a step of a trace of `law`, and the outside may fail. The steps may hold `most` bytes.
    pub(super) fn watches(&mut self, law: &Law, most: u64) {
        let outside = Some(Outside::Drawn { crash: law.crash });
        self.around.traced = Some(Traced { fires: law.fires.clone(), outside, ..Traced::default() });
        self.keeps_steps(most);
    }

    /// How many steps it has by now.
    pub(super) fn steps_made(&self) -> usize {
        self.around.traced.as_ref().map_or(0, |t| t.log.len())
    }

    /// One choice of a trace. `false`: it is not possible here.
    pub(super) fn does(&mut self, next: &Next<'l>, span: Span) -> Halted<'l, bool> {
        self.chooses();
        let done = self.made_choice(next, span)?;
        self.steps_fit().map(|()| done)
    }

    fn made_choice(&mut self, next: &Next<'l>, span: Span) -> Halted<'l, bool> {
        match next {
            Next::Call(event) => return self.happens(event),
            Next::Ready(n) => {
                let ready = self.ready()?;
                let Some(turn) = ready.get(*n as usize) else { return Ok(false) };
                self.perform(turn)?;
            }
            Next::Again(n) => {
                if *n as usize >= self.again().len() {
                    return Ok(false);
                }
                let item = self.again().remove(*n as usize);
                self.deliver(&item)?;
            }
            Next::Due(n) => return self.falls_due(*n as usize),
            Next::Advance(by) => self.advance(*by, span)?,
            Next::Crash => self.crash(),
        }
        Ok(true)
    }

    /// A call of a trace: of a rule from outside, or the start of a task. Whoever draws it is its caller, and does not
    /// make one that the rule's own `@pre` rules out, nor one that hands on what nobody owns here: `false`.
    pub(super) fn happens(&mut self, e: &Event<'l>) -> Halted<'l, bool> {
        if !owned::are_owned(self.lir, e.rule, &e.args, &self.world) {
            return Ok(false);
        }
        self.begins(e.rule, &e.args);
        let args = e.args.iter().cloned().map(Some).collect();
        let made = match self.kernel().and_then(|k| k.runs.iter().find(|t| t.task == e.rule)) {
            Some(t) => self.begin(t, args),
            None => self.outcome(e.rule, args),
        };
        match made {
            Err(_) if self.around.unowed => {
                self.around.kept.begins_not();
                Ok(false)
            }
            made => made.map(|_| true),
        }
    }

    /// The world of a program's own states, as it is drawn or given: the kernel's begin with it, at time 0.
    fn stand(&mut self, world: Vec<Value<'l>>) -> Halted<'l, ()> {
        let own = self.lir.states.iter().map(|s| s.role != StateRole::Kernel);
        for ((mine, slot), v) in own.zip(&mut self.world).zip(world) {
            if mine {
                *slot = v;
            }
        }
        for i in 0..self.lir.states.len() {
            self.placed(StateId(u32::try_from(i).unwrap_or(u32::MAX)))?;
        }
        Ok(())
    }

    /// Whatever is still under way is gone.
    fn forget(&mut self) -> Halted<'l, ()> {
        let Some(k) = self.kernel() else { return Ok(()) };
        self.joined(k.forget, Vec::new()).map(|_| ())
    }

    /// The deliveries that may come once more.
    pub(super) fn again(&mut self) -> &mut Vec<Value<'l>> {
        &mut self.around.traced.get_or_insert_default().again
    }

    /// A delivery was made: in a trace it may come once more, and the one of its lane before it no longer.
    pub(super) fn made(&mut self, item: &Value<'l>) {
        if self.around.traced.is_none() {
            return;
        }
        let lane = |v: &Value<'l>| match v {
            Value::Record(_, of) => match &of[..] {
                [commit, Value::Variant(_, tag, _)] => Some((commit.clone(), *tag)),
                _ => None,
            },
            _ => None,
        };
        let made = lane(item);
        let waits = self.kernel().map_or(&[][..], |k| &k.waits);
        let wait = |tag: u32| waits.get(tag as usize);
        let Some((commit, Some(to))) = made.map(|(commit, tag)| (commit, wait(tag))) else { return };
        if to.event.is_none() {
            return;
        }
        let same =
            |v: &Value<'l>| lane(v).is_some_and(|(c, tag)| c == commit && wait(tag).is_some_and(|w| w.rule == to.rule));
        let again = self.again();
        again.retain(|v| !same(v));
        again.push(item.clone());
    }

    fn crash(&mut self) {
        if let Some(rule) = self.kernel().and_then(|k| k.crash) {
            self.happened(rule, Vec::new(), &Ok(Value::Unit));
        }
    }
}
