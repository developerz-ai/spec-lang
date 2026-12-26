//! `all` and `race`: one step of a task that has several bodies, of which one at a time goes on.

use super::task::lost;
use crate::error::{Halt, Halted};
use crate::eval::Env;
use crate::interp::Interp;
use crate::value::{Failure, Value};
use crate::world::{Held, StepAt};
use spec_lang_diag::Diag;
use spec_lang_ir::{Branch, Expr, Over};
use spec_lang_syntax::Span;
use std::rc::Rc;

/// How far a body may go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum May {
    /// To its end.
    Go,
    /// Up to the step after the next one that is new.
    One,
    /// Up to the first step that is new.
    Look,
}

/// What a branch gave, or its failure; `None` while it has not ended.
type Stands = Option<Result<Value, Rc<Failure>>>;

/// How a branch stands.
enum Branched {
    Ended(Result<Value, Rc<Failure>>),
    /// It needs a new step.
    Open,
    /// It can do none before a run that it called has ended.
    Held(Held),
}

impl Interp<'_> {
    /// A step that no journal holds is to be done. A run that is past its time (`@within`) does none any more.
    pub(super) fn new_step(&mut self) -> Halted<()> {
        if self.task_frame()?.may == May::Look {
            return Err(Halt::Paused);
        }
        let (task, now) = (self.task_frame()?.run.task, self.world.now);
        let began = self.run_now()?.began.unwrap_or(now);
        if let Some(within) = self.prog.rule(task).budget.within.as_ref()
            && within.over != Over::Report
            && now - began > within.limit
        {
            self.machine.over = Some(within.over);
            return Err(Halt::Paused);
        }
        let frame = self.task_frame()?;
        if frame.may == May::One {
            frame.may = May::Look;
        }
        Ok(())
    }

    /// `all(a: f(x), b: g(y))`: what each gives, or the failure of the first in the source that failed.
    pub(crate) fn all(&mut self, env: &mut Env, branches: &[Branch], _span: Span) -> Halted<Value> {
        self.wait_for(env, branches, None, |stands, _| {
            if let Some(f) = stands.iter().flatten().find_map(|s| s.as_ref().err()) {
                return Some(Err(f.clone()));
            }
            let values: Option<Vec<Value>> = stands.iter().map(|s| s.as_ref()?.as_ref().ok().cloned()).collect();
            let names = || branches.iter().map(|b| b.name.clone()).collect::<Option<Vec<String>>>();
            values.map(|vs| {
                Ok(match names() {
                    Some(names) => Value::Group(Rc::new(names.into_iter().zip(vs).collect())),
                    None => Value::Tuple(Rc::from(vs)),
                })
            })
        })
    }

    /// `race(f(x), timeout(30s))`: what the first that ends well gives. When all failed, the failure of the first in the
    /// source; when the time is over before, `Timeout`.
    pub(crate) fn race(
        &mut self,
        env: &mut Env,
        branches: &[Branch],
        timeout: Option<&Expr>,
        span: Span,
    ) -> Halted<Value> {
        let limit = match timeout.map(|d| self.eval(env, d)).transpose()? {
            None => None,
            Some(Value::Time(d)) if d >= 0 => Some(d),
            Some(_) => return Err(Diag::error("E-CLAIM", span, "a `timeout` of less than nothing").into()),
        };
        self.wait_for(env, branches, limit, |stands, waited| {
            if let Some(v) = stands.iter().flatten().find_map(|s| s.as_ref().ok()) {
                return Some(Ok(v.clone()));
            }
            if stands.iter().all(Option::is_some) {
                return stands.iter().flatten().next().cloned();
            }
            let over = limit.is_some_and(|limit| waited >= limit);
            over.then(|| Err(Rc::new(Failure { name: "Timeout".into(), ty: None, data: Vec::new() })))
        })
    }

    /// Each branch goes as far as it gets without a new step. While `ends` says that this decides nothing, one of those
    /// that need one makes it, and when all that are left wait for runs, so does this, for `limit` at most. `ends` is told
    /// how long the step waits already.
    fn wait_for(
        &mut self,
        env: &mut Env,
        branches: &[Branch],
        limit: Option<i128>,
        ends: impl Fn(&[Stands], i128) -> Stands,
    ) -> Halted<Value> {
        let at = self.next_step()?;
        if let Some(gave) = self.done(at)? {
            return gave;
        }
        let now = self.world.now;
        let known = self.run_now()?.journal.began.get(&at).copied();
        let began = known.unwrap_or(now);
        if known.is_none() {
            self.journal()?.began.insert(at, now);
        }
        loop {
            let mut stands = Vec::with_capacity(branches.len());
            let (mut open, mut held) = (Vec::new(), Held::default());
            for (b, branch) in (0..).zip(branches) {
                stands.push(match self.in_branch(env, at, b, May::Look, branch)? {
                    Branched::Ended(end) => Some(end),
                    Branched::Open => {
                        open.push(b);
                        None
                    }
                    Branched::Held(on) => {
                        held.join(on);
                        None
                    }
                });
            }
            if let Some(end) = ends(&stands, now - began) {
                let gave = end.map_err(Halt::Fail);
                self.write_down(at, &gave)?;
                return gave;
            }
            if open.is_empty() {
                held.join(Held { on: Vec::new(), until: limit.map(|limit| began.saturating_add(limit)) });
                return Err(Halt::Held(Box::new(held)));
            }
            self.new_step()?;
            let which = self.machine.picks.pick(u32::try_from(open.len()).unwrap_or(u32::MAX));
            let b = open.get(which as usize).copied().ok_or_else(lost)?;
            let branch = branches.get(b as usize).ok_or_else(lost)?;
            self.in_branch(env, at, b, May::One, branch)?;
        }
    }

    fn in_branch(&mut self, env: &Env, at: StepAt, b: u32, may: May, branch: &Branch) -> Halted<Branched> {
        let mut env = env.clone();
        match self.branch(at, b, may, |it| it.eval(&mut env, &branch.value))?.0 {
            Ok(v) => Ok(Branched::Ended(Ok(v))),
            Err(Halt::Fail(f)) => Ok(Branched::Ended(Err(f))),
            Err(Halt::Paused) => Ok(Branched::Open),
            Err(Halt::Held(held)) => Ok(Branched::Held(*held)),
            Err(h) => Err(h),
        }
    }
}
