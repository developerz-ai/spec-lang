//! Tasks: a pass over a run, from the beginning of its body, in which a step that is in the journal is not done again
//! (`README.md`, Tasks).

use super::kernel::{Frame, Reply, reply};
use super::machine::{Env, Halt, Halted, Machine, PassEnd, runtime};
use super::show::exact;
use super::value::{Failure, Value};
use crate::node::{Expr, ExprKind};
use crate::program::{OpKind, TaskRuns, TypeDef};
use spec_lang_diag::Diag;
use spec_lang_ir::{ERR_TAG, HandlerId, OK_TAG, Over, RuleId};
use spec_lang_syntax::Span;
use std::rc::Rc;

/// The variant of a `Started` that holds a kept reply (`expand/runs.rs`).
pub(super) const KNOWN: u32 = 2;
const JOINED: u32 = 1;

/// The fields of a run, in order (`expand/runs.rs`).
const ARGS: usize = 2;
const BEGAN: usize = 5;

/// Where in the body of a task a pass is: in one branch of it.
#[derive(Clone, Debug)]
pub(super) struct Strand<'l> {
    runs: &'l TaskRuns,
    key: Value<'l>,
    /// The way to this branch: the number of a step and of a branch, for every block around it.
    path: Vec<i128>,
    steps: i128,
    looks: i128,
    /// How many new steps this branch may still make.
    new: New,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum New {
    Any,
    One,
    None,
}

/// What a step gave, as its journal has it: `Ok(v)` or `Err(failure)`.
fn entry<'l>(m: &Machine<'l>, site: u32, gave: &Reply<'l>, span: Span) -> Halted<'l, Value<'l>> {
    let Some(k) = m.kernel() else { return Err(runtime(span, "a step without a kernel")) };
    let (tag, v) = match gave {
        Ok(v) => (OK_TAG, v.clone()),
        Err(f) => (ERR_TAG, Value::Failure(f.clone())),
    };
    let gave = Value::Variant(m.lir.result_type, tag, Rc::new(vec![v]));
    Ok(Value::Variant(k.entry, site, Rc::new(vec![gave])))
}

/// The same back.
fn gave<'l>(entry: &Value<'l>) -> Option<Reply<'l>> {
    let Value::Variant(_, _, of) = entry else { return None };
    let Some(Value::Variant(_, tag, of)) = of.first() else { return None };
    match (tag, of.first()?) {
        (&ERR_TAG, Value::Failure(f)) => Some(Err(f.clone())),
        (_, v) => Some(Ok(v.clone())),
    }
}

impl<'l> Machine<'l> {
    fn strand(&mut self, span: Span) -> Halted<'l, &mut Strand<'l>> {
        match &mut self.around.frame {
            Frame::Run(s) => Ok(s),
            Frame::Outside | Frame::Rule => Err(runtime(span, "a step of a task outside of a run")),
        }
    }

    // ---- the journal ----

    fn noted(&mut self, last: &[i128], span: Span) -> Halted<'l, Option<Value<'l>>> {
        let (runs, key, path) = self.place(last, span)?;
        match self.call_fn(runs.noted, vec![Some(key), Some(path)])? {
            Value::Variant(_, spec_lang_ir::SOME_TAG, v) => Ok(v.first().cloned()),
            _ => Ok(None),
        }
    }

    fn note(&mut self, last: &[i128], entry: Value<'l>, span: Span) -> Halted<'l, ()> {
        let (runs, key, path) = self.place(last, span)?;
        self.joined(runs.note, vec![Some(key), Some(path), Some(entry)]).map(|_| ())
    }

    fn place(&mut self, last: &[i128], span: Span) -> Halted<'l, (&'l TaskRuns, Value<'l>, Value<'l>)> {
        let s = self.strand(span)?;
        let path = s.path.iter().chain(last).map(|n| Value::Int(*n)).collect();
        Ok((s.runs, s.key.clone(), Value::list(path)))
    }

    // ---- nodes ----

    /// `Step`, `Look`, `All` and `Race`.
    pub(super) fn task_node(&mut self, env: &mut Env<'l>, e: &'l Expr) -> Halted<'l, Value<'l>> {
        let given = match &e.kind {
            ExprKind::Step { site, call } => self.step_node(env, *site, call)?,
            ExprKind::Look { site, value } => self.look(env, *site, value)?,
            ExprKind::All { site, branches } => self.block(env, *site, branches, None, false, e.span)?,
            ExprKind::Race { site, branches, timeout } => {
                self.block(env, *site, branches, timeout.as_deref(), true, e.span)?
            }
            _ => return Err(super::expr::unsupported(e)),
        };
        given.map_err(Halt::Fail)
    }

    fn step_node(&mut self, env: &mut Env<'l>, site: u32, call: &'l Expr) -> Halted<'l, Reply<'l>> {
        let s = self.strand(call.span)?;
        let number = s.steps;
        s.steps += 1;
        if let Some(entry) = self.noted(&[number], call.span)? {
            return gave(&entry).ok_or_else(|| runtime(call.span, "a journal that no step wrote"));
        }
        self.may_step(call.span)?;
        let s = self.strand(call.span)?;
        if s.new == New::One {
            s.new = New::None;
        }
        let given = self.eval(env, call);
        let given = reply(given)?;
        let entry = entry(self, site, &given, call.span)?;
        self.note(&[number], entry, call.span)?;
        Ok(given)
    }

    /// Whether this pass makes a new step here; if not, how it ends.
    fn may_step(&mut self, span: Span) -> Halted<'l, ()> {
        let now = self.now();
        let s = self.strand(span)?;
        let (runs, key, new) = (s.runs, s.key.clone(), s.new);
        if new == New::None {
            return Err(Halt::Pass(PassEnd::Paused));
        }
        let Some(within) = self.lir.rule(runs.task).budget.within else { return Ok(()) };
        let began = match self.run_of(runs, &key).and_then(|run| run.get(BEGAN).cloned()) {
            Some(Value::Variant(_, spec_lang_ir::SOME_TAG, v)) => match v.first() {
                Some(Value::Time(t)) => *t,
                _ => now,
            },
            _ => now,
        };
        match within.over {
            _ if now - began <= within.limit => Ok(()),
            Over::Report => Ok(()),
            Over::Stop => Err(Halt::Pass(PassEnd::Enough)),
            Over::Refuse => Err(Halt::Pass(PassEnd::Overrun)),
        }
    }

    fn look(&mut self, env: &mut Env<'l>, site: u32, value: &'l Expr) -> Halted<'l, Reply<'l>> {
        let Frame::Run(s) = &mut self.around.frame else { return Err(runtime(value.span, "a look outside of a run")) };
        s.looks += 1;
        let number = -s.looks;
        if let Some(entry) = self.noted(&[number], value.span)? {
            return gave(&entry).ok_or_else(|| runtime(value.span, "a journal that no look wrote"));
        }
        let given = self.eval(env, value);
        let given = reply(given)?;
        let entry = entry(self, site, &given, value.span)?;
        self.note(&[number], entry, value.span)?;
        Ok(given)
    }

    /// `all` and `race`: every branch as far as it gets, then one new step, and again.
    fn block(
        &mut self,
        env: &mut Env<'l>,
        site: u32,
        branches: &'l [Expr],
        timeout: Option<&'l Expr>,
        race: bool,
        span: Span,
    ) -> Halted<'l, Reply<'l>> {
        let timeout = match timeout {
            Some(d) => match self.eval(env, d)? {
                Value::Time(d) => Some(d),
                _ => return Err(runtime(span, "a timeout is a Time")),
            },
            None => None,
        };
        let s = self.strand(span)?;
        let number = s.steps;
        s.steps += 1;
        if let Some(entry) = self.noted(&[number], span)? {
            return gave(&entry).ok_or_else(|| runtime(span, "a journal that no block wrote"));
        }
        let start = self.since(number, span)?;
        loop {
            let mut ends: Vec<Option<Reply<'l>>> = Vec::with_capacity(branches.len());
            for (b, e) in (0..).zip(branches) {
                ends.push(self.branch(env, e, [number, b], New::None)?);
            }
            let late = timeout.is_some_and(|d| self.now() >= start.saturating_add(d));
            if let Some(end) = decided(&ends, race, late) {
                let entry = entry(self, site, &end, span)?;
                self.note(&[number], entry, span)?;
                return Ok(end);
            }
            self.may_step(span)?;
            let live: Vec<usize> = (0..branches.len()).filter(|b| ends[*b].is_none()).collect();
            let b = live[self.pick(live.len())];
            self.branch(env, &branches[b], [number, i128::try_from(b).unwrap_or(0)], New::One)?;
            let s = self.strand(span)?;
            if s.new == New::One {
                s.new = New::None;
            }
        }
    }

    /// When the block with this number began: now, the first time.
    fn since(&mut self, number: i128, span: Span) -> Halted<'l, i128> {
        let at = [number, -1];
        if let Some(Value::Variant(_, _, of)) = self.noted(&at, span)?
            && let Some(Value::Time(t)) = of.first()
        {
            return Ok(*t);
        }
        let Some(k) = self.kernel() else { return Err(runtime(span, "a block without a kernel")) };
        let TypeDef::Sum { variants } = &self.lir.ty(k.entry).def else {
            return Err(runtime(span, "a journal that is no sum"));
        };
        let last = u32::try_from(variants.len().saturating_sub(1)).unwrap_or(u32::MAX);
        let now = self.now();
        self.note(&at, Value::Variant(k.entry, last, Rc::new(vec![Value::Time(now)])), span)?;
        Ok(now)
    }

    /// Evaluates one branch as far as it gets with `new` steps; `None`: it wants another.
    fn branch(&mut self, env: &mut Env<'l>, e: &'l Expr, at: [i128; 2], new: New) -> Halted<'l, Option<Reply<'l>>> {
        let outer = self.enter(at, new, e.span)?;
        let mark = env.mark();
        let given = self.eval(env, e);
        env.truncate(mark);
        self.around.frame = outer;
        match reply(given) {
            Ok(r) => Ok(Some(r)),
            Err(Halt::Pass(PassEnd::Paused)) => Ok(None),
            Err(h) => Err(h),
        }
    }

    /// Goes into a branch; gives the frame to come back to.
    fn enter(&mut self, at: [i128; 2], new: New, span: Span) -> Halted<'l, Frame<'l>> {
        let s = self.strand(span)?;
        let path = s.path.iter().copied().chain(at).collect();
        let inner = Strand { runs: s.runs, key: s.key.clone(), path, steps: 0, looks: 0, new };
        Ok(std::mem::replace(&mut self.around.frame, Frame::Run(inner)))
    }

    /// A task called by a task: its steps are of this run.
    pub(super) fn inline(&mut self, r: RuleId, args: Vec<Option<Value<'l>>>) -> Halted<'l, Value<'l>> {
        let span = self.lir.rule(r).info.span;
        let s = self.strand(span)?;
        let (number, new) = (s.steps, s.new);
        s.steps += 1;
        let outer = self.enter([number, 0], new, span)?;
        let given = self.rule_body(r, args);
        let inner = std::mem::replace(&mut self.around.frame, outer);
        if let (Frame::Run(inner), Frame::Run(s)) = (inner, &mut self.around.frame) {
            s.new = inner.new;
        }
        given
    }

    // ---- runs ----

    fn run_of(&self, t: &TaskRuns, key: &Value<'l>) -> Option<Rc<Vec<Value<'l>>>> {
        let Some(Value::Map(runs)) = self.world.get(t.runs.index()) else { return None };
        match runs.get(key) {
            Some(Value::Record(_, fields)) => Some(fields.clone()),
            _ => None,
        }
    }

    /// The task's arguments, from the one value that a run keeps them in.
    fn args_of(&self, t: &TaskRuns, run: &[Value<'l>]) -> Vec<Value<'l>> {
        match (self.lir.rule(t.task).params.len(), run.get(ARGS)) {
            (0, _) | (_, None) => Vec::new(),
            (1, Some(v)) => vec![v.clone()],
            (_, Some(Value::Tuple(vs))) => vs.to_vec(),
            (_, Some(v)) => vec![v.clone()],
        }
    }

    /// One pass over an attempt: to its end in a test, to its next new step in a trace. What it ended with, if it did.
    fn pass(&mut self, t: &'l TaskRuns, key: &Value<'l>, new: New) -> Halted<'l, Option<(Vec<Value<'l>>, Reply<'l>)>> {
        let Some(run) = self.run_of(t, key) else { return Ok(None) };
        let args = self.args_of(t, &run);
        if matches!(run.get(BEGAN), Some(Value::Variant(_, spec_lang_ir::NONE_TAG, _))) {
            self.joined(t.began, vec![Some(key.clone())])?;
        }
        let strand = Strand { runs: t, key: key.clone(), path: Vec::new(), steps: 0, looks: 0, new };
        let outer = std::mem::replace(&mut self.around.frame, Frame::Run(strand));
        let given = self.rule_body(t.task, args.iter().cloned().map(Some).collect());
        self.around.frame = outer;
        let end = match reply(given) {
            Ok(r) => r,
            Err(Halt::Pass(PassEnd::Paused)) => return Ok(None),
            Err(Halt::Pass(PassEnd::Enough)) => Ok(Value::Unit),
            Err(Halt::Pass(PassEnd::Overrun)) => Err(Rc::new(Failure { name: "Overrun".into(), data: Vec::new() })),
            Err(h) => return Err(h),
        };
        Ok(Some((args, end)))
    }

    /// Goes on with a run, and ends it when its attempt was the last.
    pub(super) fn advance_run(&mut self, t: &'l TaskRuns, key: Value<'l>) -> Halted<'l, ()> {
        let new = if self.around.traced.is_some() { New::One } else { New::Any };
        let Some((args, end)) = self.pass(t, &key, new)? else { return Ok(()) };
        if self.over(t, key, &end, false)? {
            self.committed();
            self.happened(t.task, args, &end);
        }
        Ok(())
    }

    /// Whether the run ended with this end of an attempt.
    fn over(&mut self, t: &'l TaskRuns, key: Value<'l>, end: &Reply<'l>, direct: bool) -> Halted<'l, bool> {
        match end {
            Ok(v) => self.joined(t.well, vec![Some(key), Some(v.clone())]).map(|_| true),
            Err(f) => {
                let shown = exact(self.lir, &Value::Failure(f.clone()));
                let shown = shown.strip_prefix("fail ").unwrap_or(&shown);
                let args = [key, Value::text(&f.name), Value::text(shown), Value::Bool(direct)];
                let ended = self.joined(t.failed, args.into_iter().map(Some).collect())?;
                Ok(ended == Value::Bool(true))
            }
        }
    }

    /// A test calls a task: one attempt, to its end (`README.md`, Tasks, 12).
    pub(super) fn direct(&mut self, r: RuleId, args: Vec<Option<Value<'l>>>) -> Halted<'l, Value<'l>> {
        let span = self.lir.rule(r).info.span;
        let Some(t) = self.kernel().and_then(|k| k.runs.iter().find(|t| t.task == r)) else {
            return Err(runtime(span, "a task without a table of its runs"));
        };
        let (tag, of) = match self.joined(t.start, args)? {
            Value::Variant(_, tag, of) => (tag, of),
            _ => return Err(runtime(span, "a start that gave nothing")),
        };
        let first = of.first().cloned();
        match (tag, first) {
            (KNOWN, v) => Ok(v.unwrap_or(Value::Unit)),
            (JOINED, _) | (_, None) => {
                let what = "a call of a task whose run waits for its next attempt";
                Err(Diag::unsupported(span, what).into())
            }
            (_, Some(key)) => {
                let Some((_, end)) = self.pass(t, &key, New::Any)? else {
                    return Err(runtime(span, "an attempt that did not end"));
                };
                self.over(t, key, &end, true)?;
                end.map_err(Halt::Fail)
            }
        }
    }

    // ---- the outside ----

    /// A call to the outside: its request or its reply may be lost, and it may arrive twice.
    pub(super) fn send(
        &mut self,
        h: HandlerId,
        op: u32,
        name: &str,
        args: Vec<Value<'l>>,
        span: Span,
    ) -> Halted<'l, Value<'l>> {
        let Some(o) = self.lir.handler(h).ops.get(op as usize).filter(|o| o.kind == OpKind::Task) else {
            return self.arm(h, op, name, args, span);
        };
        let how = self.answer(o.fails.is_some());
        let lost = || Halt::fail(o.fails.as_deref().unwrap_or("Lost"));
        if how == Answer::LosesRequest {
            return Err(lost());
        }
        let given = self.arm(h, op, name, args.clone(), span)?;
        match how {
            Answer::Twice => self.arm(h, op, name, args, span).map(|_| given),
            Answer::LosesReply => Err(lost()),
            Answer::Crashes => Err(Halt::Pass(PassEnd::Paused)),
            Answer::Replies | Answer::LosesRequest => Ok(given),
        }
    }

    fn answer(&mut self, can_fail: bool) -> Answer {
        match self.around.traced.as_mut().and_then(|t| t.outside.as_mut()) {
            Some(&mut Outside::Drawn { crash }) => {
                return match self.pick(8) {
                    5 if can_fail => Answer::LosesReply,
                    6 if can_fail => Answer::LosesRequest,
                    7 if crash => Answer::Crashes,
                    _ => Answer::Replies,
                };
            }
            Some(Outside::Planned { plan, made }) => {
                let n = made.len();
                made.push(can_fail);
                let is_hit = n == plan.from || plan.on && n > plan.from;
                let is_possible = can_fail || plan.how == Answer::Crashes;
                return if is_hit && is_possible { plan.how } else { Answer::Replies };
            }
            None => {}
        }
        if !can_fail {
            return Answer::Replies;
        }
        let f = &mut self.around.faults;
        for (left, how) in [
            (&mut f.requests, Answer::LosesRequest),
            (&mut f.replies, Answer::LosesReply),
            (&mut f.twice, Answer::Twice),
        ] {
            if *left > 0 {
                *left -= 1;
                return how;
            }
        }
        Answer::Replies
    }
}

/// What becomes of the calls to the outside in a trace.
#[derive(Clone, Debug)]
pub(crate) enum Outside {
    /// Now and then one is lost, or cut off by a crash.
    Drawn { crash: bool },
    /// It is written down. `made`: of each so far, whether it can be lost.
    Planned { plan: Planned, made: Vec<bool> },
}

/// Which calls to the outside go wrong, counted from the first one of the trace.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Planned {
    pub(crate) from: usize,
    /// And every one after it.
    pub(crate) on: bool,
    pub(crate) how: Answer,
}

impl Planned {
    /// Every call is answered.
    pub(crate) const NOTHING: Planned = Planned { from: 0, on: false, how: Answer::Replies };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Answer {
    Replies,
    LosesReply,
    LosesRequest,
    Twice,
    Crashes,
}

/// What a block came to, when these are the ends of its branches (`README.md`, Tasks, 6).
fn decided<'l>(ends: &[Option<Reply<'l>>], race: bool, late: bool) -> Option<Reply<'l>> {
    let mut ended = ends.iter().flatten();
    let all = ends.iter().all(Option::is_some);
    if !race {
        if let Some(failed) = ended.clone().find(|e| e.is_err()) {
            return Some(failed.clone());
        }
        let values = all.then(|| ended.filter_map(|e| e.clone().ok()).collect())?;
        return Some(Ok(Value::Tuple(Rc::new(values))));
    }
    if let Some(well) = ended.clone().find(|e| e.is_ok()) {
        return Some(well.clone());
    }
    if all {
        return ended.next().cloned();
    }
    late.then(|| Err(Rc::new(Failure { name: "Timeout".into(), data: Vec::new() })))
}
