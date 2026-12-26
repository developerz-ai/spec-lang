//! Random traces: a start world reached by random calls, then random calls
//! of the traced rules, every argument generated from its parameter's type.
//! What those calls cause happens too, in any order the language allows and between them: a run is a list of choices.

mod close;
mod pair;

use crate::generate::{Draw, value};
use crate::owned;
use crate::reach::{Around, times};
use crate::scenario::{Ctx, halt_diag};
use crate::tail::tail;
pub(crate) use close::{Close, is_close};
pub(crate) use pair::Pair;
pub use pair::Turn;
use spec_lang_diag::{Diag, Severity};
use spec_lang_engine::display::show;
use spec_lang_engine::machine::Within;
use spec_lang_engine::machine::clock::Tie;
use spec_lang_engine::machine::faults::{Planned, Wrong};
use spec_lang_engine::machine::policy::{Outside, Policy, Timers};
use spec_lang_engine::{Event, Halted, Interp, Snapshot, Step, Tail, Trace, Value, World};
use spec_lang_ir::laws::{called, is_prompt, looks_ahead, start_rules};
use spec_lang_ir::*;
use spec_lang_world::choice::{self, Kind, Picks, View};
use spec_lang_world::table::Table;
use spec_lang_world::{Rng, seed_for};
use std::collections::BTreeMap;
use std::rc::Rc;

/// One thing that happens next, and the row of numbers that says which of several comes first while it does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    /// What devices put into their registers before it: the device, the field, the value.
    pub registers: Vec<(DeviceId, u32, Value)>,
    pub next: Next,
    pub order: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Next {
    Call(Rc<Event>),
    /// The n-th thing that waits runs: a listener.
    Ready(u32),
    /// The n-th delivery that was made comes once more.
    Again(u32),
    /// The n-th of the things that are due next happens, at its time, and nothing it causes.
    Due(u32),
    /// The process stops and starts again: what a run has written down stays.
    Crash,
    /// The clock moves by so many nanoseconds, and what falls due happens on the way with all it causes.
    Advance(i128),
}

impl Choice {
    pub fn calls(e: Rc<Event>) -> Self {
        Choice { registers: Vec::new(), next: Next::Call(e), order: 0 }
    }

    /// The call it is, if it is one.
    pub fn call(&self) -> Option<&Rc<Event>> {
        match &self.next {
            Next::Call(e) => Some(e),
            Next::Ready(_) | Next::Again(_) | Next::Due(_) | Next::Crash | Next::Advance(_) => None,
        }
    }
}

/// How much may follow the calls that lead to a start.
const SETTLED: u32 = 100;

/// How much may fall due in one choice of a trace.
pub const MOST_DUE: u32 = 100;

/// Choices one after the other, each with the steps it made: a call makes one.
#[derive(Clone, Debug, Default)]
pub(crate) struct Part {
    choices: Vec<Choice>,
    /// How many steps there were when each choice was done.
    made: Vec<usize>,
    /// What each choice did that is no step.
    beside: Vec<Beside>,
}

/// What a choice did that is no step.
#[derive(Clone, Debug, Default)]
pub(crate) struct Beside {
    /// How far the clock moved.
    pub(crate) by: i128,
    /// Each time that several things fell due together.
    pub(crate) ties: Vec<Tie>,
    /// The calls to the outside that went wrong.
    pub(crate) wrong: Vec<Wrong>,
    /// Where the numbers begin that it drew, when it drew some from a row of its own ([`Chances`]).
    pub(crate) drew: Option<u64>,
    /// What the rule that it calls calls itself, in a run that is made to hear that ([`TraceRun::listened`]).
    pub(crate) within: Vec<Event>,
}

/// The chance of two runs that are compared: a call draws from a row of its own, which is given by the call and by how
/// many like it came before. So what one organisation is answered does not hang on what the others did.
#[derive(Clone, Debug)]
pub(crate) struct Chances {
    /// How often each call was made, as text.
    made: BTreeMap<String, u64>,
    /// The number of each choice of either run, by what it is and how many like it came before, in the order they were
    /// made, those of the first run first. Its identities are counted from there.
    numbers: BTreeMap<(String, u64), u64>,
    /// The number of the first.
    from: u64,
}

/// How many identities one choice can make where two runs are compared.
const IDS: u64 = 1 << 20;

/// Where the chance of a choice begins.
#[derive(Clone, Copy)]
struct Row {
    entropy: u64,
    ids: u64,
}

impl Chances {
    /// Of the runs that begin in `w`.
    fn at(w: &World) -> Self {
        Chances { made: BTreeMap::new(), numbers: BTreeMap::new(), from: w.flight.drawn.ids / IDS + 1 }
    }

    /// Of the run beside this one, which is over: what both do has one number.
    fn beside(&self) -> Self {
        Chances { made: BTreeMap::new(), ..self.clone() }
    }

    /// Where the chance of `choice` begins in a world of `seed`.
    fn of(&mut self, prog: &Program, seed: u64, choice: &Choice) -> Row {
        let what = match choice.call() {
            Some(e) => show(prog, &Value::Event(e.clone())),
            None => choice.order.to_string(),
        };
        let before = self.made.entry(what.clone()).or_default();
        *before += 1;
        let like = *before - 1;
        let entropy = if choice.call().is_some() { seed_for(seed, &what, like) } else { choice.order };
        let next = self.from + self.numbers.len() as u64;
        Row { entropy, ids: *self.numbers.entry((what, like)).or_insert(next) * IDS }
    }
}

impl Part {
    fn did(&mut self, choice: Choice, steps: usize, beside: Beside) {
        self.choices.push(choice);
        self.made.push(steps);
        self.beside.push(beside);
    }

    pub(crate) fn choices(&self) -> &[Choice] {
        &self.choices
    }

    /// How far the clock moved in all of them.
    pub(crate) fn passed(&self) -> i128 {
        self.beside.iter().map(|beside| beside.by).sum()
    }

    /// Each choice with the numbers of the steps it made.
    pub(crate) fn turns(&self) -> impl Iterator<Item = (&Choice, std::ops::Range<usize>, &Beside)> {
        let from = std::iter::once(0).chain(self.made.iter().copied());
        let steps = from.zip(&self.made).map(|(from, to)| from..*to);
        self.choices.iter().zip(steps).zip(&self.beside).map(|((choice, steps), beside)| (choice, steps, beside))
    }

    /// What can stand for each choice: what its rule calls, where `is_named` is false of the rule, else the choice itself.
    pub(crate) fn passed_on(&self, is_named: impl Fn(RuleId) -> bool) -> Vec<Vec<Choice>> {
        let instead = |(choice, _, beside): (&Choice, std::ops::Range<usize>, &Beside)| {
            let is_ours = choice.call().and_then(|e| e.rule()).is_none_or(&is_named);
            if is_ours || beside.within.is_empty() {
                return vec![choice.clone()];
            }
            let calls = beside.within.iter().map(|e| Choice {
                registers: Vec::new(),
                next: Next::Call(Rc::new(e.clone())),
                ..*choice
            });
            let mut calls: Vec<Choice> = calls.collect();
            calls[0].registers.clone_from(&choice.registers);
            calls
        };
        self.turns().map(instead).collect()
    }

    /// The choices that led to the first `n` steps.
    fn cut(&mut self, n: usize) {
        let last = self.made.iter().position(|made| *made >= n).map_or(self.made.len(), |i| i + 1);
        let last = if n == 0 { 0 } else { last };
        self.choices.truncate(last);
        self.made.truncate(last);
        self.beside.truncate(last);
        self.made.iter_mut().for_each(|made| *made = (*made).min(n));
    }
}

/// What a trace starts from.
#[derive(Clone, Debug, Default)]
pub enum Start {
    /// The initial world, and the calls that lead on from it.
    #[default]
    Reached,
    /// A world drawn from the types and the laws. Nobody looked for calls that lead there.
    Drawn(World),
    /// The world of the law's `@given` as the program has it now. What waits there goes on in the trace.
    Given,
}

impl Start {
    /// The world that was drawn.
    pub fn drawn(&self) -> Option<&World> {
        if let Start::Drawn(world) = self { Some(world) } else { None }
    }
}

/// One executed trace.
#[derive(Clone, Debug, Default)]
pub(crate) struct TraceRun {
    pub(crate) start: Start,
    /// What its world draws from.
    pub(crate) seed: u64,
    /// Which of its calls to the outside go wrong; `None`: it is drawn for each.
    pub(crate) faults: Option<Planned>,
    /// The steps that built the start world (not part of `t`).
    pub(crate) prefix: Vec<(Rc<Event>, Value)>,
    /// The choices that made them.
    pub(crate) before: Part,
    /// The choices that made the trace.
    pub(crate) after: Part,
    /// The trace's steps with their replies.
    pub(crate) steps: Vec<(Rc<Event>, Value)>,
    /// The start world, then the world after each step.
    pub(crate) worlds: Vec<World>,
    /// What comes after the last step, where the law asks for it.
    pub(crate) tail: Tail,
    /// Why the call after the last step has no reply. The steps before it are a trace all the same.
    pub(crate) stopped: Option<Diag>,
    /// What was to happen when it stopped.
    pub(crate) halted: Option<Choice>,
    /// From the start on, of a run that is compared with another.
    pub(crate) chances: Option<Chances>,
}

impl TraceRun {
    /// A trace without steps, from `w`.
    pub(crate) fn at(w: World) -> Self {
        TraceRun { start: Start::Drawn(w.clone()), worlds: vec![w], ..TraceRun::default() }
    }

    /// The run as a law sees it.
    pub(crate) fn trace(&self) -> Trace {
        let world = |(i, w): (u32, &World)| Value::World(Rc::new(Snapshot { world: w.clone(), index: i }));
        let states: Vec<Value> = (0..).zip(&self.worlds).map(world).collect();
        let around = states.iter().zip(states.iter().skip(1)).zip(self.worlds.iter().skip(1));
        let steps = (0..).zip(&self.steps).zip(around);
        let steps = steps.map(|((index, (event, reply)), ((before, after), end))| {
            Value::Step(Rc::new(Step {
                event: Value::Event(event.clone()),
                reply: reply.clone(),
                at: end.now,
                index,
                before: before.clone(),
                after: after.clone(),
            }))
        });
        Trace { steps: steps.collect(), states, tail: self.tail.clone() }
    }

    /// Nobody asks for its worlds any more but for the first: what made them is enough to make them again.
    pub(crate) fn lets_go(&mut self) {
        self.worlds.truncate(1);
        self.tail = Tail::default();
    }

    /// The run up to its first `n` steps. It did not stop there.
    pub(crate) fn cut(mut self, n: usize) -> Self {
        if n < self.steps.len() {
            (self.stopped, self.halted) = (None, None);
            self.tail = Tail::default();
            self.steps.truncate(n);
            self.worlds.truncate(n + 1);
            self.after.cut(n);
        }
        self
    }

    /// The same run once more, with what each rule that it calls calls itself. `None` for one that stopped.
    pub(crate) fn listened(&self, ctx: &Ctx<'_>, moves: &Moves) -> Option<Self> {
        let moves = Moves { listens: true, ..moves.clone() };
        let TraceRun { start, seed, faults, before, after, .. } = self;
        replay(ctx, &moves, start, *seed, *faults, before.choices(), after.choices()).ok()
    }

    /// Does what `choice` says in `it`, and keeps the steps it made. `false`: it is not possible there.
    fn step(&mut self, ctx: &Ctx<'_>, it: &mut Interp<'_>, choice: Choice) -> Result<bool, Diag> {
        it.chooses();
        let began = it.world.now;
        let chance = self.chances.as_mut().map(|chances| chances.of(ctx.prog, self.seed, &choice));
        if let Some(Row { entropy, ids }) = chance {
            let drawn = &mut Rc::make_mut(&mut it.world.flight).drawn;
            (drawn.entropy, drawn.ids) = (entropy, ids);
        }
        let done = perform(ctx, it, &choice);
        let mut done = done.and_then(|done| it.steps_fit().map(|()| done).map_err(|h| halt_diag(ctx.prog, h, None)));
        if chance.is_some_and(|row| it.world.flight.drawn.ids > row.ids + IDS) {
            let what = format!("one call took more than {IDS} fresh ids, where two runs are compared");
            done = Err(Diag::new(Severity::Error, "E-RUNTIME", what));
        }
        for r in it.machine.log.take().into_iter().flatten() {
            self.steps.push((Rc::new(r.event), r.reply));
            self.worlds.push(r.after);
        }
        it.machine.log = Some(Vec::new());
        let done = done.inspect_err(|_| self.halted = Some(choice.clone()))?;
        if done {
            let drew = chance.map(|row| row.entropy).filter(|from| it.world.flight.drawn.entropy != *from);
            let (ties, wrong) = (std::mem::take(&mut it.machine.ties), std::mem::take(&mut it.machine.wrong));
            let within = it.machine.within.as_mut().map(|within| std::mem::take(&mut within.calls)).unwrap_or_default();
            self.after.did(choice, self.steps.len(), Beside { by: it.world.now - began, ties, wrong, drew, within });
        }
        Ok(done)
    }

    /// [`Self::step`] with `next`. What it draws on its way comes from `rng`, which goes on after it.
    fn draw(&mut self, ctx: &Ctx<'_>, it: &mut Interp<'_>, next: Next, rng: &mut Rng) -> Result<bool, Diag> {
        let registers = registers(ctx, it, rng, &next)?;
        let done = self.step(ctx, it, Choice { registers, next, order: rng.state() });
        // What a step that stops has drawn is drawn: the law's other parameters come after it.
        if let Picks::Drawn(after) = std::mem::take(&mut it.machine.picks) {
            *rng = after;
        }
        done
    }

    /// [`Self::draw`]. `false`: the trace ends there, since that is not possible or stopped on the way.
    pub(crate) fn goes(&mut self, ctx: &Ctx<'_>, it: &mut Interp<'_>, next: Next, rng: &mut Rng) -> bool {
        self.draw(ctx, it, next, rng).unwrap_or_else(|d| {
            self.stopped = Some(d);
            false
        })
    }

    /// Leads `it` to where the trace starts: a world that was drawn, or what up to `prefix` random calls make of the
    /// initial one.
    pub(crate) fn is_led_to(
        &mut self,
        ctx: &Ctx<'_>,
        it: &mut Interp<'_>,
        rng: &mut Rng,
        moves: &Moves,
    ) -> Result<(), Diag> {
        let calls = if let Start::Reached = self.start { rng.below(u64::from(ctx.cfg.prefix) + 1) } else { 0 };
        // Where every rule of the modules reaches a foreign body, the initial world is the one that is known to be
        // reached.
        let calls = if moves.prefix.is_empty() { 0 } else { calls };
        for _ in 0..calls {
            let prefix = owned::callable(ctx.prog, &moves.prefix, &it.world);
            if prefix.is_empty() {
                break;
            }
            let next = Next::Call(random_event(ctx, it, rng, &prefix, None)?);
            let registers = registers(ctx, it, rng, &next)?;
            self.step(ctx, it, Choice { registers, next, order: 0 })?;
            self.settle(ctx, it, rng)?;
        }
        self.starts(it, moves);
        Ok(())
    }

    /// Runs what waits, `rng` saying which of several first: nothing is under way where a trace starts. Events that
    /// cause each other for ever are, after [`SETTLED`] of them.
    fn settle(&mut self, ctx: &Ctx<'_>, it: &mut Interp<'_>, rng: &mut Rng) -> Result<(), Diag> {
        for _ in 0..SETTLED {
            match count(it.waiting()) {
                0 => break,
                n => {
                    let which = choice::one_of(rng, n);
                    self.draw(ctx, it, Next::Ready(which), rng)?
                }
            };
        }
        Ok(())
    }

    /// Watches what comes after the last step, where the law asks for it. A run that stops on the way says why, as one
    /// that stops in the trace does.
    pub(crate) fn look_ahead(&mut self, ctx: &Ctx<'_>, it: &mut Interp<'_>, moves: &Moves) {
        let Some(law) = moves.ahead.filter(|_| self.stopped.is_none()) else { return };
        let horizon = longest(ctx, law).map(|d| it.world.now.saturating_add(d));
        match tail(ctx, it, self.steps.len(), horizon) {
            Ok(tail) => self.tail = tail,
            Err(d) => self.stopped = Some(d.with_note("in what comes after the trace, when nobody calls any more")),
        }
    }

    /// Take what happened so far as what led to the start, which is where `it` is. A delivery made before it does not
    /// come again after it: no step of the trace caused that one. What is under way goes on only from a `@given`, which
    /// says that it is. From here on the outside may fail.
    pub(crate) fn starts(&mut self, it: &mut Interp<'_>, moves: &Moves) {
        let flight = Rc::make_mut(&mut it.world.flight);
        flight.again = Table::default();
        if !matches!(self.start, Start::Given) {
            flight.queue.clear();
            flight.runs.forget();
        }
        it.machine.policy.outside = self.faults.map_or(Outside::Drawn, Outside::Planned);
        self.prefix = std::mem::take(&mut self.steps);
        self.before = std::mem::take(&mut self.after);
        self.worlds = vec![it.world.clone()];
        it.starts_anew();
        self.chances = moves.by_call.then(|| Chances::at(&it.world));
    }
}

/// How long after a trace the law asks for at most; `None` where it says no time that is known here.
fn longest(ctx: &Ctx<'_>, law: LawId) -> Option<i128> {
    let mut it = ctx.interp().ok()?;
    let times = looks_ahead(ctx.prog, law).into_iter().map(|d| match it.eval_closed(d?) {
        Ok(Value::Time(d)) => Some(d),
        _ => None,
    });
    times.collect::<Option<Vec<i128>>>()?.into_iter().max()
}

fn perform(ctx: &Ctx<'_>, it: &mut Interp<'_>, choice: &Choice) -> Result<bool, Diag> {
    let ran = |r: Halted<bool>| r.map_err(|h| halt_diag(ctx.prog, h, None));
    it.machine.picks = Picks::Drawn(Rng::new(choice.order));
    for (device, field, v) in &choice.registers {
        it.world.put(*device, *field, v.clone());
    }
    match &choice.next {
        Next::Call(e) => {
            let call = || spec_lang_engine::display::call(ctx.prog, e);
            let Some(rule) = e.rule() else {
                return Err(Diag::new(Severity::Error, "E-UNSUPPORTED", format!("unsupported: {}", call())));
            };
            if !owned::are_owned(ctx.prog, rule, &e.args, &it.world) {
                return Ok(false);
            }
            if let Some(within) = &mut it.machine.within {
                *within = Within { of: Some(rule), calls: Vec::new() };
            }
            let span = ctx.prog.rule(rule).info.name_span;
            let done = match it.step(rule, e.args.clone()) {
                // Whoever draws a call is its caller, and does not make one that the rule's own `@pre` rules out.
                Err(_) if it.machine.unowed => Ok(false),
                made => made.map(|_| true),
            };
            done.map_err(|h| halt_diag(ctx.prog, h, Some(span)).with_note(format!("while running {}", call())))
        }
        Next::Ready(n) => ran(it.run_ready(*n as usize)),
        Next::Again(n) => ran(it.run_again(*n as usize)),
        // Also where a smaller case leaves out that it ran.
        Next::Due(_) | Next::Advance(_) if it.machine.policy.prompt && it.waiting() > 0 => Ok(false),
        Next::Due(n) => ran(it.run_due(*n as usize)),
        Next::Crash => ran(it.crash().map(|()| true)),
        Next::Advance(by) => ran(it.advance(*by).map(|()| true)),
    }
}

/// What may happen in the traces of a law.
#[derive(Clone, Debug)]
pub(crate) struct Moves {
    /// The rules a trace calls. What they cause runs too.
    pub(crate) calls: Vec<RuleId>,
    /// The rules whose calls may lead to a start world.
    pub(crate) prefix: Vec<RuleId>,
    /// The rules that time calls.
    timers: Vec<RuleId>,
    /// Time passes.
    timed: bool,
    /// The process may stop: the law traces `crash`.
    pub(crate) crash: bool,
    /// The law, where it asks what comes after the last step.
    pub(crate) ahead: Option<LawId>,
    /// Time passes only while nothing waits.
    pub(crate) prompt: bool,
    /// Each call draws from a row of its own.
    by_call: bool,
    /// What a rule calls is noted.
    listens: bool,
}

impl Moves {
    /// Those of the traces that `l` is judged on; `None` for a law without. What comes after one is watched where the law
    /// asks for it.
    pub(crate) fn of_law(prog: &Program, l: LawId) -> Option<Self> {
        let (_, set) = prog.law(l).trace()?;
        let ahead = (!looks_ahead(prog, l).is_empty()).then_some(l);
        let by_call = prog.law(l).is_of_pairs() && prog.draws();
        Some(Moves { ahead, prompt: is_prompt(prog, l), by_call, ..Moves::of(prog, set) })
    }

    pub(crate) fn of(prog: &Program, set: &TraceSet) -> Self {
        let timers = prog.timers().into_iter().map(|(r, ..)| r).filter(|r| set.rules.contains(r)).collect();
        let (calls, prefix) = (called(prog, set), start_rules(prog, set));
        let crash = set.rules.contains(&prog.core.ids.crash);
        let timed = prog.is_timed(set);
        Moves { calls, prefix, timers, timed, crash, ahead: None, prompt: false, by_call: false, listens: false }
    }
}

/// An interpreter that keeps what happens, step by step, and lets a delivery come twice. Of the timers only those that
/// the law traces fire.
pub(crate) fn traced<'p>(ctx: &Ctx<'p>, moves: &Moves, start: &Start, seed: u64) -> Result<Interp<'p>, Diag> {
    let mut it = match start {
        Start::Given => ctx.at_the_given()?,
        Start::Reached | Start::Drawn(_) => ctx.interp()?,
    };
    if let Start::Drawn(w) = start {
        it.world = w.clone();
    }
    match start {
        _ if !ctx.draws => {}
        Start::Given if ctx.row_is_given => it.seed_ids(seed),
        _ => it.seed(seed),
    }
    it.keeps_steps(ctx.cfg.kept);
    it.machine.within = moves.listens.then(Within::default);
    it.machine.policy = Policy {
        timers: Timers::Only(moves.timers.clone()),
        again: true,
        // On the way to the start every call to the outside is answered.
        outside: Outside::AsAsked,
        crash: moves.crash,
        steps: true,
        ties: true,
        most_due: Some(MOST_DUE),
        prompt: moves.prompt,
    };
    Ok(it)
}

/// A call of one of `rules`, each of which can be called in the world as it is ([`owned::callable`]). In a close trace it
/// is about what this one is about.
pub(crate) fn random_event(
    ctx: &Ctx<'_>,
    it: &mut Interp<'_>,
    rng: &mut Rng,
    rules: &[RuleId],
    mut close: Option<&mut Close>,
) -> Result<Rc<Event>, Diag> {
    let Some(&rule) = rng.pick(rules) else {
        return Err(Diag::new(Severity::Error, "E-GEN", "a trace with no rules"));
    };
    let (world, known) = (it.world.clone(), ctx.known()?);
    let mut owned = owned::draw(ctx.prog, rule, &world, rng);
    if let Some(close) = &mut close {
        close.looks(&world, rng);
    }
    let mut draw = Draw::new(rng, Around::world(&world), &ctx.fits, ctx.marks, &known).growing(ctx.growth);
    let mut args = Vec::new();
    for (i, p) in ctx.prog.rule(rule).params.iter().enumerate() {
        let of_few = |draw: &mut Draw<'_>| close.as_ref()?.argument(rule, i, draw);
        args.push(match owned.remove(&i).or_else(|| of_few(&mut draw)) {
            Some(v) => v,
            None => value(it, &mut draw, &p.ty, ctx.marks.param(p)).map_err(|e| e.into_diag(p.span))?,
        });
    }
    Ok(Rc::new(Event::call(rule, args)))
}

/// What the devices of the program may have changed before `next`, when that is a call: of each register that can be read,
/// every other time, a value of its type.
fn registers(
    ctx: &Ctx<'_>,
    it: &mut Interp<'_>,
    rng: &mut Rng,
    next: &Next,
) -> Result<Vec<(DeviceId, u32, Value)>, Diag> {
    let p = ctx.prog;
    let mut out = Vec::new();
    if p.devices.is_empty() || !matches!(next, Next::Call(_)) {
        return Ok(out);
    }
    let (world, known) = (it.world.clone(), ctx.known()?);
    let mut draw = Draw::new(rng, Around::world(&world), &ctx.fits, ctx.marks, &known);
    for (d, device) in (0..).map(DeviceId).zip(&p.devices) {
        let TypeDef::Record(fields) = &p.ty(device.ty).def else { continue };
        for (i, (f, register)) in (0..).zip(fields.iter().zip(&device.registers)) {
            if register.access != RegisterAccess::WriteOnly && draw.keeps() {
                out.push((d, i, value(it, &mut draw, &f.ty, ctx.marks.field(f)).map_err(|e| e.into_diag(f.span))?));
            }
        }
    }
    Ok(out)
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// What happens next in `it`.
fn next(
    ctx: &Ctx<'_>,
    it: &mut Interp<'_>,
    rng: &mut Rng,
    moves: &Moves,
    close: Option<&mut Close>,
) -> Result<Option<Next>, Diag> {
    let calls = close.as_ref().map_or(&moves.calls, |close| &close.rules);
    let calls = owned::callable(ctx.prog, calls, &it.world).into_owned();
    let ready = count(it.waiting());
    let view = View {
        calls: !calls.is_empty(),
        ready,
        timed: moves.timed && !(moves.prompt && ready > 0),
        again: count(it.repeatable()),
        crash: moves.crash,
    };
    let Some(kind) = choice::draw(rng, &view) else { return Ok(None) };
    Ok(match kind {
        Kind::Call => Some(Next::Call(random_event(ctx, it, rng, &calls, close)?)),
        Kind::Ready(n) => Some(Next::Ready(n)),
        Kind::Again(n) => Some(Next::Again(n)),
        Kind::Advance => Some(passes(ctx, it, rng, close.is_some())?),
        Kind::Crash => Some(Next::Crash),
    })
}

/// Time passes: exactly until something is due, which happens alone so that a call may come before the next, or for any
/// length near one that the program names. A close trace goes mostly to the next moment: one that the world keeps, or a
/// length of the program after it, or one at which something is due.
fn passes(ctx: &Ctx<'_>, it: &mut Interp<'_>, rng: &mut Rng, is_close: bool) -> Result<Next, Diag> {
    let now = it.world.now;
    let first = it.due().map_err(|h| halt_diag(ctx.prog, h, None))?;
    let due = count(first.len());
    if is_close && rng.chance(3, 4) {
        let falls = first.first().map(|first| first.at.max(now));
        let kept = times(ctx.marks, &*ctx.known()?, &it.world);
        let edges = kept.iter().flat_map(|t| ctx.durations().iter().map(|d| t.saturating_add(*d)));
        let kept = edges.filter(|t| *t > now).min();
        let goes_on = if falls.is_some() && kept.is_some() && rng.chance(1, 2) { falls } else { kept.or(falls) };
        if let Some(next) = goes_on {
            return Ok(match choice::near(rng, next - now) {
                None if falls == Some(next) => Next::Due(choice::one_of(rng, due)),
                None => Next::Advance(next - now),
                Some(by) => Next::Advance(by),
            });
        }
    }
    if due > 0 && rng.below(2) == 0 {
        return Ok(Next::Due(choice::one_of(rng, due)));
    }
    Ok(Next::Advance(choice::length(rng, ctx.durations()).max(1)))
}

/// Generate and run one trace of what `moves` allows, from `start`: from the initial world after up to `prefix` random
/// calls. It is an error when it has no start.
pub(crate) fn generate(
    ctx: &Ctx<'_>,
    rng: &mut Rng,
    moves: &Moves,
    start: Start,
    seed: u64,
    is_close: bool,
) -> Result<TraceRun, Diag> {
    let mut it = traced(ctx, moves, &start, seed)?;
    let mut run = TraceRun { start, seed, ..TraceRun::default() };
    run.is_led_to(ctx, &mut it, rng, moves)?;
    // What a law asks of the time after a trace is asked of a short one too.
    let steps = if moves.ahead.is_some() { rng.below(u64::from(ctx.cfg.steps) + 1) } else { ctx.cfg.steps.into() };
    let mut close = is_close.then(|| Close::draw(ctx, rng, &moves.calls));
    for _ in 0..steps {
        if run.steps.len() >= choice::LONG {
            break;
        }
        let Some(next) = next(ctx, &mut it, rng, moves, close.as_mut())? else { break };
        if !run.goes(ctx, &mut it, next, rng) && run.stopped.is_some() {
            break;
        }
    }
    run.look_ahead(ctx, &mut it, moves);
    Ok(run)
}

/// The run that [`generate`] gives up because a call on the way to the start stops it. Those calls are its steps, from
/// the initial world on. `None` where the way leads there.
pub(crate) fn stops_on_the_way(ctx: &Ctx<'_>, rng: &mut Rng, moves: &Moves, seed: u64) -> Option<TraceRun> {
    let mut it = traced(ctx, moves, &Start::Reached, seed).ok()?;
    let mut run = TraceRun { seed, worlds: vec![it.world.clone()], ..TraceRun::default() };
    run.stopped = Some(run.is_led_to(ctx, &mut it, rng, moves).err()?);
    Some(run)
}

/// Make fixed choices again from the same start: used while shrinking. One that is not possible any more is left out.
/// It is an error when one of them stops the run.
pub(crate) fn replay(
    ctx: &Ctx<'_>,
    moves: &Moves,
    start: &Start,
    seed: u64,
    faults: Option<Planned>,
    prefix: &[Choice],
    choices: &[Choice],
) -> Result<TraceRun, Diag> {
    let mut run = as_far_as_it_goes(ctx, moves, start, seed, faults, prefix, choices)?;
    match run.stopped.take_if(|_| run.halted.is_some()) {
        Some(d) => Err(d),
        None => Ok(run),
    }
}

/// [`replay`] of a run that may stop.
pub(crate) fn as_far_as_it_goes(
    ctx: &Ctx<'_>,
    moves: &Moves,
    start: &Start,
    seed: u64,
    faults: Option<Planned>,
    prefix: &[Choice],
    choices: &[Choice],
) -> Result<TraceRun, Diag> {
    let (mut run, mut it) = lead(ctx, moves, start, seed, faults, prefix)?;
    run.stopped = choices.iter().find_map(|c| run.step(ctx, &mut it, c.clone()).err());
    run.look_ahead(ctx, &mut it, moves);
    Ok(run)
}

/// A run that stands where its trace starts: in `start`, or where `prefix` leads.
fn lead<'p>(
    ctx: &Ctx<'p>,
    moves: &Moves,
    start: &Start,
    seed: u64,
    faults: Option<Planned>,
    prefix: &[Choice],
) -> Result<(TraceRun, Interp<'p>), Diag> {
    let mut it = traced(ctx, moves, start, seed)?;
    let mut run = TraceRun { start: start.clone(), seed, faults, ..TraceRun::default() };
    for c in prefix {
        run.step(ctx, &mut it, c.clone())?;
    }
    if !matches!(run.start, Start::Given) {
        run.settle(ctx, &mut it, &mut Rng::new(0))?;
    }
    run.starts(&mut it, moves);
    Ok((run, it))
}
