//! Tasks: steps that are each done once, whatever stops between them (card, Rules and effects).
//!
//! Nothing of a run is kept but its journal. To go on, its body is evaluated from the beginning: a step that is in the
//! journal gives what it gave, and the first one that is not is done.

use super::Frame;
use super::clock::Waits;
use super::follows::Follows;
use super::wait::May;
use crate::error::{Halt, Halted};
use crate::eval::Env;
use crate::interp::Interp;
use crate::value::{Event, Failure, Value};
use crate::world::{Cause, Dead, Entry, Held, Item, Journal, Run, RunId, RunKey, RunState, StepPath};
use spec_lang_diag::{Diag, Severity};
use spec_lang_ir::*;
use spec_lang_syntax::Span;
use std::collections::BTreeSet;
use std::rc::Rc;

/// Where in a run of a task evaluation is.
#[derive(Clone, Debug)]
pub struct TaskFrame {
    pub run: RunKey,
    /// The steps and branches around this body: `[2, 0]` is the first branch of step 2. Empty in the run's own body.
    pub(super) within: Vec<u32>,
    /// How many steps of this body were met, and how many states it read.
    pub(super) steps: u32,
    looks: u32,
    pub(super) may: May,
}

/// How an attempt ended: what it gave, or its failure.
pub(super) type End = Result<Value, Rc<Failure>>;

/// What a start came to.
pub(super) enum Started {
    Began(RunKey),
    /// A run with this key lives: they are one.
    Joined(RunKey),
    /// The run with this key ended well.
    Replayed(Value),
}

/// The steps of one turn beside those of the body: starting a run, its journal and its end are work, and tasks that start
/// each other without an end do little else.
const TURN: u64 = 20;

/// What a start is about to do.
enum Start {
    New(New),
    Known(Started),
}

/// A run that is about to be.
struct New {
    key: RunKey,
    args: Rc<Vec<Value>>,
    attempt: u32,
    died: Option<u64>,
}

impl New {
    fn first(key: RunKey, args: Rc<Vec<Value>>) -> New {
        New { key, args, attempt: 1, died: None }
    }

    /// A run that ended in failure may be started again under its key.
    fn again(key: RunKey, last: &Run) -> New {
        New { key, args: last.args.clone(), attempt: last.attempt + 1, died: last.died }
    }
}

/// The first wait of `backoff: exponential`, and the longest: 1 s and 1 h.
const FIRST_WAIT: i128 = 1_000_000_000;
const LONGEST_WAIT: i128 = 3_600 * FIRST_WAIT;

impl Interp<'_> {
    // ---- a body and its steps ----

    pub(super) fn task_frame(&mut self) -> Halted<&mut TaskFrame> {
        match &mut self.machine.frame {
            Frame::Task(frame) => Ok(frame),
            _ => Err(lost()),
        }
    }

    fn run_key_now(&self) -> Halted<&RunKey> {
        if let Frame::Task(frame) = &self.machine.frame { Ok(&frame.run) } else { Err(lost()) }
    }

    pub(super) fn run_now(&self) -> Halted<&Run> {
        self.world.flight.runs.get(self.run_key_now()?).ok_or_else(lost)
    }

    /// What the attempt under way has done, to be written.
    pub(super) fn journal(&mut self) -> Halted<&mut Journal> {
        let key = self.run_key_now()?.clone();
        Rc::make_mut(&mut self.world.flight).runs.journal(&key).ok_or_else(lost)
    }

    /// The place of the next step of the body that is running.
    pub(super) fn next_step(&mut self) -> Halted<StepPath> {
        let frame = self.task_frame()?;
        frame.steps += 1;
        Ok(StepPath(frame.within.iter().copied().chain([frame.steps - 1]).collect()))
    }

    /// What the step at `path` gave, if it was done.
    pub(super) fn done(&self, path: &StepPath) -> Halted<Option<Halted<Value>>> {
        let entry = self.run_now()?.journal.steps.get(path).cloned();
        Ok(entry.map(|e| match e {
            Entry::Done(v) => Ok(v),
            Entry::Failed(f) => Err(Halt::Fail(f)),
            Entry::Called(run) => Err(Halt::Held(Box::new(Held { on: vec![run], until: None }))),
        }))
    }

    /// Writes down what the step at `path` gave. One that was cut off gave nothing and is done again.
    pub(super) fn write_down(&mut self, path: StepPath, gave: &Halted<Value>) -> Halted<()> {
        let entry = match gave {
            Ok(v) => Entry::Done(v.clone()),
            Err(Halt::Fail(f)) => Entry::Failed(f.clone()),
            Err(_) => return Ok(()),
        };
        self.journal()?.steps.insert(path, entry);
        Ok(())
    }

    /// The next step of the body: what the journal says it gave, or `act`, which is done now.
    pub(crate) fn step_of_task(&mut self, act: impl FnOnce(&mut Self) -> Halted<Value>) -> Halted<Value> {
        let path = self.next_step()?;
        if let Some(gave) = self.done(&path)? {
            return gave;
        }
        self.new_step()?;
        let frame = std::mem::replace(&mut self.machine.frame, Frame::Read);
        let gave = act(self);
        self.machine.frame = frame;
        self.write_down(path, &gave)?;
        gave
    }

    /// A state that the body itself reads. It is no step, but a body that is evaluated again has to take the same way.
    pub(crate) fn look(&mut self, s: StateId, span: Span) -> Halted<Value> {
        let frame = self.task_frame()?;
        frame.looks += 1;
        let path = StepPath(frame.within.iter().copied().chain([frame.looks - 1]).collect());
        if let Some(v) = self.run_now()?.journal.looks.get(&path) {
            return Ok(v.clone());
        }
        let v = self.world.states.get(s.index()).cloned();
        let v = v.ok_or_else(|| Diag::error("E-RUNTIME", span, "a state read before the world exists"))?;
        self.journal()?.looks.insert(path, v.clone());
        Ok(v)
    }

    /// `f` as the branch `b` of the step at `path`, and how much of what it may do is left.
    pub(super) fn branch(
        &mut self,
        path: &StepPath,
        b: u32,
        may: May,
        f: impl FnOnce(&mut Self) -> Halted<Value>,
    ) -> Halted<(Halted<Value>, May)> {
        let outer = self.task_frame()?.clone();
        let within = path.0.iter().copied().chain([b]).collect();
        let inner = TaskFrame { run: outer.run.clone(), within, steps: 0, looks: 0, may };
        self.machine.frame = Frame::Task(Box::new(inner));
        let gave = f(self);
        let left = self.task_frame()?.may;
        self.machine.frame = Frame::Task(Box::new(outer));
        Ok((gave, left))
    }

    /// A call of a task that has runs of its own: the step starts one or joins the one that has its key, and gives what
    /// that comes to. That it was called is written down with the start, so nothing calls it twice.
    pub(super) fn call_run(&mut self, r: RuleId, args: Vec<Option<Value>>) -> Halted<Value> {
        let path = self.next_step()?;
        if let Some(gave) = self.done(&path)? {
            return gave;
        }
        self.new_step()?;
        let frame = std::mem::replace(&mut self.machine.frame, Frame::Read);
        let came = self.commit_start(r, args);
        self.machine.frame = frame;
        let gave = match came {
            Ok(Started::Began(run) | Started::Joined(run)) => {
                let caller = self.run_key_now()?.clone();
                Rc::make_mut(&mut self.world.flight).runs.calls(caller, run.clone());
                self.journal()?.steps.insert(path.clone(), Entry::Called(run));
                return self.done(&path)?.unwrap_or_else(|| Err(lost()));
            }
            Ok(Started::Replayed(v)) => Ok(v),
            Err(h) => Err(h),
        };
        self.write_down(path, &gave)?;
        gave
    }

    /// Any other task that a task calls: its steps are steps of this run.
    pub(super) fn inline(&mut self, r: RuleId, args: Vec<Option<Value>>) -> Halted<Value> {
        let path = self.next_step()?;
        if let Some(gave) = self.done(&path)? {
            return gave;
        }
        let may = self.task_frame()?.may;
        let (gave, left) = self.branch(&path, 0, may, |it| it.task_body(r, args))?;
        self.task_frame()?.may = left;
        self.write_down(path, &gave)?;
        gave
    }

    /// What `r` checks and its body, as far as its steps may go. Its steps are done for who called it.
    fn task_body(&mut self, r: RuleId, args: Vec<Option<Value>>) -> Halted<Value> {
        let caller = self.machine.caller.clone();
        let gave = self.checked_body(r, args);
        self.machine.caller = caller;
        gave
    }

    fn checked_body(&mut self, r: RuleId, args: Vec<Option<Value>>) -> Halted<Value> {
        let d = self.prog.rule(r);
        let mut env = self.bind(&d.info, &d.params, args)?;
        self.called_by(&env);
        let at = StepPath(self.task_frame()?.within.clone());
        if !self.run_now()?.journal.admitted.contains(&at) {
            self.reading(|it| {
                it.access(&mut env, DeclRef::Rule(r), &d.access)?;
                it.entry_moves(&mut env, r, &d.entry_moves)?;
                it.check_pre(&mut env, &d.info, &d.pre)?;
                d.guards.iter().try_for_each(|g| it.clause(&mut env, DeclRef::Rule(r), "guard", g))
            })?;
            self.journal()?.admitted.insert(at);
        }
        self.save_old(&mut env, &d.info, &d.post)?;
        let v = self.named_body(&mut env, d)?;
        self.check_result(&env, &d.info, &d.result, &v)?;
        self.check_post(&mut env, &d.info, &d.post, &v)?;
        Ok(v)
    }

    /// `f`, which reads the world as it is and is no part of a body.
    fn reading<T>(&mut self, f: impl FnOnce(&mut Self) -> Halted<T>) -> Halted<T> {
        let frame = std::mem::replace(&mut self.machine.frame, Frame::Read);
        let gave = f(self);
        self.machine.frame = frame;
        gave
    }

    // ---- starts ----

    /// `ship.start(order)`: a part of the commit it stands in. The run begins once that has ended.
    pub(crate) fn start(&mut self, env: &mut Env, task: RuleId, args: &Args, _span: Span) -> Halted<Value> {
        let args = self.eval_args(env, args)?;
        match self.machine.frame {
            Frame::Task(_) => return self.step_of_task(|it| it.commit_start(task, args).map(|_| Value::Unit)),
            Frame::Outside => {
                let begun = self.begin(task, args);
                self.settle()?;
                begun?;
            }
            Frame::Rule(_) | Frame::Read => drop(self.start_run(task, args)?),
        }
        Ok(Value::Unit)
    }

    /// A start from outside every body: a commit of its own, and a step when it is refused or its reply is kept. One that
    /// began a run or joined one is no step: the run is, when it ends.
    pub(super) fn begin(&mut self, task: RuleId, args: Vec<Option<Value>>) -> Halted<()> {
        let given: Vec<Value> = args.iter().map_while(Option::clone).collect();
        let before = self.machine.log.is_some().then(|| self.world.clone());
        let gave = self.commit_start(task, args);
        let reply = match &gave {
            Ok(Started::Began(_) | Started::Joined(_)) => None,
            Ok(Started::Replayed(v)) => Some(Ok(v.clone())),
            Err(h) => Some(Err(h.clone())),
        };
        if let (Some(before), Some(reply)) = (before, reply) {
            self.note_step(Event::call(task, given), &reply, before);
        }
        gave.map(drop)
    }

    /// [`Self::start_run`] as a commit of its own.
    fn commit_start(&mut self, task: RuleId, args: Vec<Option<Value>>) -> Halted<Started> {
        let mut came = None;
        self.ordered(|it| {
            it.reading(|it| {
                came = Some(it.start_run(task, args.clone())?);
                Ok(Value::Unit)
            })
        })?;
        came.ok_or_else(lost)
    }

    /// The run under the key of this start: a new one, one that lives, or one that ended well.
    fn start_run(&mut self, task: RuleId, args: Vec<Option<Value>>) -> Halted<Started> {
        let world = self.world.clone();
        let start = match self.try_start(task, args) {
            Ok(start) => start,
            Err(h) => {
                self.world = world;
                return Err(h);
            }
        };
        // Nothing takes a new run back from here: what it is written to need not be a copy.
        drop(world);
        match start {
            Start::New(new) => Ok(Started::Began(self.new_run(new))),
            Start::Known(known) => Ok(known),
        }
    }

    fn try_start(&mut self, task: RuleId, args: Vec<Option<Value>>) -> Halted<Start> {
        let d = self.prog.rule(task);
        let mut env = self.bind(&d.info, &d.params, args)?;
        self.made(DeclRef::Rule(task), &env);
        let args = Rc::new(env.values());
        // Before the key: a stranger neither takes one nor learns that somebody has it.
        self.access(&mut env, DeclRef::Rule(task), &d.access)?;
        let key = self.run_key(&mut env, task, d)?;
        Ok(match self.world.flight.runs.get(&key) {
            None => Start::New(New::first(key, args)),
            Some(run) if run.args != args => return Err(Halt::fail("KeyReused")),
            Some(Run { state: RunState::Live, .. }) => Start::Known(Started::Joined(key)),
            Some(Run { state: RunState::Done(v), .. }) => Start::Known(Started::Replayed(v.clone())),
            Some(run @ Run { state: RunState::Ended(_), .. }) => Start::New(New::again(key, run)),
        })
    }

    /// The `@idempotent` key, or the number of the start.
    fn run_key(&mut self, env: &mut Env, task: RuleId, d: &RuleDecl) -> Halted<RunKey> {
        let id = match &d.idempotent {
            Some(key) => RunId::Keyed(self.eval(env, key)?),
            None => RunId::Fresh(self.world.flight.drawn.starts),
        };
        Ok(RunKey { task, id })
    }

    fn new_run(&mut self, new: New) -> RunKey {
        let now = self.world.now;
        let flight = Rc::make_mut(&mut self.world.flight);
        let seq = flight.drawn.starts;
        flight.drawn.starts += 1;
        let run = Run { died: new.died, ..Run::new(seq, now, new.args, new.attempt) };
        flight.runs.insert(new.key.clone(), run);
        new.key
    }

    // ---- turns ----

    /// One turn of a run: in a test the attempt to its end, in a trace one new step and all that needs none after it.
    pub(super) fn turn(&mut self, key: &RunKey) -> Halted<()> {
        self.pays_for(TURN, self.prog.rule(key.task).info.name_span)?;
        let may = if self.machine.policy.steps { May::One } else { May::Go };
        let event = self.event_of(key);
        match self.pass(key, may) {
            Ok(None) => Ok(()),
            Ok(Some(end)) => self.attempt_over(key, end),
            Err(h) => Err(self.while_running(h, &event)),
        }
    }

    fn event_of(&self, key: &RunKey) -> Event {
        let args = self.world.flight.runs.get(key).map(|r| r.args.to_vec()).unwrap_or_default();
        Event::call(key.task, args)
    }

    /// Evaluates the body of a run as far as it may go. `None`: it waits at a step.
    fn pass(&mut self, key: &RunKey, may: May) -> Halted<Option<End>> {
        let now = self.world.now;
        let runs = &mut Rc::make_mut(&mut self.world.flight).runs;
        let args = runs.change(key, |run| {
            run.began.get_or_insert(now);
            run.args.iter().cloned().map(Some).collect()
        });
        let args = args.ok_or_else(lost)?;
        let frame = TaskFrame { run: key.clone(), within: Vec::new(), steps: 0, looks: 0, may };
        let outer = std::mem::replace(&mut self.machine.frame, Frame::Task(Box::new(frame)));
        self.machine.over = None;
        let gave = self.task_body(key.task, args);
        self.machine.frame = outer;
        match (self.machine.over.take(), gave) {
            (Some(Over::Stop), _) => Ok(Some(Ok(Value::Unit))),
            (Some(Over::Refuse), _) => {
                Ok(Some(Err(Rc::new(Failure { name: "Overrun".into(), ty: None, data: Vec::new() }))))
            }
            (_, Ok(v)) => Ok(Some(Ok(v))),
            (_, Err(Halt::Fail(f))) => Ok(Some(Err(f))),
            (_, Err(Halt::Paused | Halt::Crashed)) => Ok(None),
            (_, Err(Halt::Held(held))) => self.hold(key, *held).map(|()| None),
            (_, Err(h)) => Err(h),
        }
    }

    /// The run waits for others, unless nothing could ever wake it.
    fn hold(&mut self, key: &RunKey, held: Held) -> Halted<()> {
        let runs = &mut Rc::make_mut(&mut self.world.flight).runs;
        runs.change(key, |run| (run.waits_for, run.due) = (held.on, held.until)).ok_or_else(lost)?;
        let (mut seen, mut todo) = (BTreeSet::from([key]), vec![key]);
        while let Some(at) = todo.pop() {
            self.pays_for(1, self.prog.rule(key.task).info.name_span)?;
            let Some(run) = self.world.flight.runs.get(at) else { continue };
            if run.due.is_some() || run.waits_for.is_empty() {
                return Ok(());
            }
            todo.extend(run.waits_for.iter().filter(|on| seen.insert(on)));
        }
        let named = |key: &RunKey| crate::display::call(self.prog, &self.event_of(key));
        let others: Vec<String> = seen.iter().filter(|on| **on != key).map(|on| format!("`{}`", named(on))).collect();
        let on = if others.is_empty() { "itself".to_string() } else { others.join(", ") };
        let what = format!("`{}` waits for {on}, and nothing is left that could end one of them", named(key));
        let d = Diag::new(Severity::Failure, "F-BLOCKED", what);
        Err(Halt::Blocked(Box::new(d.with_span(self.prog.rule(key.task).info.name_span))))
    }

    /// An attempt is over: another one follows, or the run has ended.
    fn attempt_over(&mut self, key: &RunKey, end: End) -> Halted<()> {
        let d = self.prog.rule(key.task);
        if self.world.flight.runs.get(key).is_some_and(|run| run.once) {
            self.over(key, &end, false);
            return Ok(());
        }
        let event = self.event_of(key);
        let before = self.machine.log.is_some().then(|| self.world.clone());
        let now = self.world.now;
        if let Err(f) = &end {
            let clause = d.retry.iter().find(|r| r.on.as_ref().is_none_or(|e| e.name == f.name));
            let runs = &mut Rc::make_mut(&mut self.world.flight).runs;
            let args = runs.change(key, |run| {
                let Some(clause) = clause.filter(|c| run.tries < c.tries) else { return Some(run.args.clone()) };
                let wait = wait_after(clause.backoff, run.tries);
                run.due = (wait > 0).then_some(now + wait);
                run.attempt += 1;
                run.tries += 1;
                run.began = None;
                run.journal = Rc::default();
                None
            });
            let Some(args) = args.ok_or_else(lost)? else { return Ok(()) };
            let named = clause.into_iter().chain(&d.retry).find_map(|r| r.exhausted.as_ref());
            if let Some(x) = named {
                let flight = Rc::make_mut(&mut self.world.flight);
                let (commit, cause) = (flight.commits, Cause::Exhausted(x.args.clone()));
                flight.queue.push(Item { commit, to: x.rule, args, cause });
            }
            self.machine.refused.push((event.clone(), f.clone()));
        }
        self.over(key, &end, true);
        Rc::make_mut(&mut self.world.flight).commits += 1;
        if let Some(before) = before {
            self.note_step(event, &end.map_err(Halt::Fail), before);
        }
        Ok(())
    }

    /// The run has ended. What stays of it is its answer to whoever waits, what its key has to answer, and what
    /// `tasks.dead` lists.
    fn over(&mut self, key: &RunKey, end: &End, started: bool) {
        self.tell_end(key, end);
        let now = self.world.now;
        let flight = Rc::make_mut(&mut self.world.flight);
        let Some(run) = flight.runs.remove(key) else { return };
        let mut run = Rc::unwrap_or_clone(run);
        if end.is_ok() || started {
            run.died.take().into_iter().for_each(|number| drop(flight.dead.remove(&number)));
        }
        if let (Err(f), true) = (end, started) {
            let error = f.clone();
            run.died = Some(flight.dies(Dead { run: key.clone(), attempt: run.attempt, error, at: now }));
        }
        if let RunId::Keyed(_) = key.id {
            run.journal = Rc::default();
            run.state = match end {
                Ok(v) => RunState::Done(v.clone()),
                Err(f) => RunState::Ended(f.clone()),
            };
            flight.runs.insert(key.clone(), run);
        }
    }

    /// What `key` came to is what the steps that called it give, and who waited for it goes on.
    fn tell_end(&mut self, key: &RunKey, end: &End) {
        let of_key = |e: &Entry| matches!(e, Entry::Called(run) if run == key);
        let runs = &mut Rc::make_mut(&mut self.world.flight).runs;
        for caller in runs.callers(key) {
            runs.change(&caller, |run| {
                if run.journal.steps.values().any(of_key) {
                    for e in Rc::make_mut(&mut run.journal).steps.values_mut().filter(|e| of_key(e)) {
                        *e = end.clone().map_or_else(Entry::Failed, Entry::Done);
                    }
                }
                // One that has ended, or that a branch left behind, is in the journal of a run that waits for others.
                if run.waits_for.contains(key) {
                    run.wake();
                }
            });
        }
        if let Some((_, answer)) = self.machine.awaited.as_mut().filter(|(run, _)| run == key) {
            *answer = Some(end.clone());
        }
    }

    /// `deliver(post)` in a test: one attempt, and nothing follows a failure. It is done to its end before anything else
    /// runs, unless it waits for a run that it called. Where a run with its key lives the call joins that one.
    pub(super) fn direct(&mut self, task: RuleId, args: Vec<Option<Value>>) -> Halted<Value> {
        let d = self.prog.rule(task);
        let mut env = self.bind(&d.info, &d.params, args)?;
        self.made(DeclRef::Rule(task), &env);
        let args = Rc::new(env.values());
        let key = self.reading(|it| {
            it.access(&mut env, DeclRef::Rule(task), &d.access)?;
            it.run_key(&mut env, task, d)
        })?;
        let new = match self.world.flight.runs.get(&key) {
            None => New::first(key, args),
            Some(run) if run.args != args => return Err(Halt::fail("KeyReused")),
            Some(Run { state: RunState::Done(v), .. }) => return Ok(v.clone()),
            Some(run @ Run { state: RunState::Ended(_), .. }) => New::again(key, run),
            Some(Run { state: RunState::Live, .. }) => return self.await_end(key),
        };
        let key = self.new_run(new);
        Rc::make_mut(&mut self.world.flight).runs.change(&key, |run| run.once = true).ok_or_else(lost)?;
        match self.pass(&key, May::Go)? {
            Some(end) => {
                self.over(&key, &end, false);
                end.map_err(Halt::Fail)
            }
            None => self.await_end(key),
        }
    }

    /// What the run comes to: everything that waits runs, and when nothing does the clock moves to what falls due next, as
    /// `clock.advance` moves it, until the run has ended.
    fn await_end(&mut self, key: RunKey) -> Halted<Value> {
        self.machine.awaited = Some((key, None));
        let mut call = Follows::default();
        loop {
            self.settle_after(&mut call)?;
            if let Some((_, Some(end))) = self.machine.awaited.take_if(|(_, end)| end.is_some()) {
                return end.map_err(Halt::Fail);
            }
            let due = self.due()?;
            // What a timer causes on the way follows its ring and not the call.
            let is_ring = due.first().is_some_and(|due| matches!(due.what, Waits::Timer(..)));
            if !is_ring {
                self.counts(&mut call)?;
            }
            if !self.fall_due(&due, 0)? {
                return Err(lost());
            }
            if is_ring {
                self.settle()?;
            }
        }
    }

    /// `tasks.drain()`, `tasks.dead`.
    pub(crate) fn tasks(&mut self, op: EngineOp, _args: Vec<Value>, span: Span) -> Halted<Value> {
        match op {
            EngineOp::TasksDrain => self.drain().map(|()| Value::Unit),
            EngineOp::TasksDead => self.dead(span),
            _ => Err(Halt::unsupported(span, format!("`{}`", op.symbol()))),
        }
    }

    /// `run.attempt`, `run.due`, `run.key`: of the run whose body asks, and in its key when it would be due.
    pub(crate) fn of_run(&mut self, op: EngineOp, span: Span) -> Halted<Value> {
        let run = match &self.machine.frame {
            Frame::Task(frame) => self.world.flight.runs.get(&frame.run).map(|run| (&frame.run, run)),
            _ => None,
        };
        match (op, run) {
            (EngineOp::RunAttempt, Some((_, run))) => Ok(Value::Int(run.attempt.into())),
            (EngineOp::RunKey, Some((key, _))) => Ok(Value::Text(key_text(self.prog, key).into())),
            (EngineOp::RunDue, Some((_, run))) => Ok(Value::Time(run.at)),
            // The key of a run that is about to start.
            (EngineOp::RunDue, None) => Ok(Value::Time(self.world.now)),
            _ => Err(Halt::unsupported(span, format!("`{}`", op.symbol()))),
        }
    }

    /// The runs that ended in failure, each a `Dead`.
    fn dead(&mut self, span: Span) -> Halted<Value> {
        let p = self.prog;
        let ty = p.types.iter().position(|t| p.is_core(&t.info) && t.info.name == "Dead");
        let ty = ty.and_then(|i| u32::try_from(i).ok()).map(TypeId);
        let ty = ty.ok_or_else(|| Halt::unsupported(span, "`tasks.dead`"))?;
        let text = |s: String| Value::Text(s.into());
        let one = |dead: &Dead| {
            let key = key_text(p, &dead.run);
            let task = p.qualified(&p.rule(dead.run.task).info);
            let error = crate::display::exact(p, &Value::Failure(dead.error.clone()));
            // As it stands behind `fail`.
            let error = error.strip_prefix("fail ").unwrap_or(&error).to_string();
            let fields =
                vec![text(task), text(key), Value::Int(dead.attempt.into()), text(error), Value::Time(dead.at)];
            Value::Record(ty, Rc::from(fields))
        };
        Ok(Value::list(self.world.flight.dead.values().map(one).collect()))
    }
}

/// How a run is called: by its key, or by the number of its start.
fn key_text(p: &Program, run: &RunKey) -> String {
    match &run.id {
        RunId::Keyed(v) => crate::display::exact(p, v),
        RunId::Fresh(n) => format!("#{n}"),
    }
}

/// A step without a run around it: a bug of the engine.
pub(super) fn lost() -> Halt {
    Halt::escaped().into()
}

/// How long a run sleeps after its `tries`-th try, in nanoseconds.
fn wait_after(backoff: Backoff, tries: u32) -> i128 {
    match backoff {
        Backoff::None => 0,
        Backoff::Fixed(d) => d,
        // Doubled twelve times it is more than an hour.
        Backoff::Exponential => (FIRST_WAIT << tries.saturating_sub(1).min(12)).min(LONGEST_WAIT),
    }
}
