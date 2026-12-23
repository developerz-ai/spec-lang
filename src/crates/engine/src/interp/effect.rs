//! The effects of a library's handler, run by its pretend.

use super::Interp;
use crate::error::Halted;
use crate::eval::Env;
use crate::machine::Frame;
use crate::value::Value;
use spec_lang_diag::Diag;
use spec_lang_ir::*;

impl Interp<'_> {
    /// Run an operation of a handler with its pretend: bind the pretend's
    /// state and the arguments, run the arm, keep the new state. An argument
    /// left out takes its default, with those before it in scope.
    pub(crate) fn run_effect(
        &mut self,
        e: Effect,
        args: Vec<Option<Value>>,
        span: spec_lang_syntax::Span,
    ) -> Halted<Value> {
        let prog = self.prog;
        let name = prog.effect_name(e);
        let params = prog.effect_op(e).and_then(|op| op.params.as_deref()).unwrap_or(&[]);
        let args = self.effect_args(&name, params, args, span)?;
        if let Some(op) = prog.effect_op(e).and_then(|op| op.native).filter(|op| op.is_of_a_run()) {
            return self.of_run(op, span);
        }
        if let Frame::Task(_) = self.machine.frame {
            return self.step_of_task(|it| it.perform(e, args, span));
        }
        self.perform(e, args, span)
    }

    /// [`Self::run_effect`] once its arguments are known: an operation of core, one that waits for a reply, or another.
    fn perform(&mut self, e: Effect, args: Vec<Value>, span: spec_lang_syntax::Span) -> Halted<Value> {
        match self.prog.effect_op(e) {
            Some(HandlerOp { native: Some(op), .. }) => self.native(*op, args, span),
            Some(op @ HandlerOp { kind: OpKind::Task, .. }) => self.outside(e, op, args, span),
            _ => self.pretend(e, args, span),
        }
    }

    /// The arm of the handler's pretend.
    pub(crate) fn pretend(&mut self, e: Effect, args: Vec<Value>, span: spec_lang_syntax::Span) -> Halted<Value> {
        let prog = self.prog;
        let name = prog.effect_name(e);
        let (Some(installed), Some(op)) = (self.machine.installed.get(&e.handler), prog.effect_op(e)) else {
            return Err(nobody_answers(prog, e.handler, &name, span).into());
        };
        let (pretend, config) = (prog.pretend(installed.pretend), installed.config.clone());
        let Some(Some(arm)) = pretend.arms.get(e.op as usize) else {
            return Err(Diag::error("E-UNSUPPORTED", span, format!("`{name}`: its pretend has no arm")).into());
        };
        for (p, a) in op.params.iter().flatten().zip(&args) {
            if let Some(reason) = self.conform(a, &p.ty, LabelSet::of(&p.labels))? {
                return Err(Diag::error("E-CLAIM", span, format!("argument `{}` of `{name}`: {reason}", p.name)).into());
            }
        }
        let mut env = Env::default();
        for (p, v) in pretend.config.iter().zip(config) {
            env.push(p.name, v);
        }
        let state = self.handlers.get(e.handler.index()).cloned().unwrap_or_default();
        for (p, v) in pretend.state.iter().zip(state) {
            env.push(p.name, v);
        }
        for (n, v) in arm.params.iter().zip(args) {
            env.push(*n, v);
        }
        let v = self.eval(&mut env, &arm.body)?;
        let state: Vec<Value> = pretend.state.iter().filter_map(|p| env.get(p.name).cloned()).collect();
        if let Some(slot) = self.handlers.get_mut(e.handler.index()) {
            *slot = state;
        }
        Ok(v)
    }

    fn effect_args(
        &mut self,
        name: &str,
        params: &[Param],
        args: Vec<Option<Value>>,
        span: spec_lang_syntax::Span,
    ) -> Halted<Vec<Value>> {
        let mut env = Env::default();
        let mut given = Vec::with_capacity(args.len());
        for (p, a) in params.iter().zip(args) {
            let v = match (a, &p.default) {
                (Some(v), _) => v,
                (None, Some(d)) => self.eval(&mut env, d)?,
                (None, None) => {
                    return Err(Diag::error("E-TYPE-ARITY", span, format!("`{name}` needs its `{}`", p.name)).into());
                }
            };
            env.push(p.name, v.clone());
            given.push(v);
        }
        Ok(given)
    }

    /// Perform an operation of core: its library gives it a name and types, and no body.
    pub(super) fn native(&mut self, op: EngineOp, args: Vec<Value>, span: spec_lang_syntax::Span) -> Halted<Value> {
        match op {
            EngineOp::ClockNow | EngineOp::ClockAt | EngineOp::ClockAdvance => self.clock(op, args, span),
            EngineOp::IdFresh | EngineOp::RandomInt | EngineOp::RandomToken | EngineOp::RandomSeed => {
                self.random(op, args, span)
            }
            EngineOp::NetDrop | EngineOp::NetDuplicate | EngineOp::StoreConflict | EngineOp::Crash => {
                self.fault(op, args, span)
            }
            EngineOp::TasksDrain
            | EngineOp::TasksDead
            | EngineOp::RunAttempt
            | EngineOp::RunDue
            | EngineOp::RunKey
            | EngineOp::RunConcurrency
            | EngineOp::RunRate => self.tasks(op, args, span),
            EngineOp::HandlerCalls | EngineOp::RowsIdentity | EngineOp::RowsRemoved => self.rows(op, args, span),
        }
    }
}

/// An operation of a handler that no pretend stands for: there is none, or the test has to name one.
fn nobody_answers(prog: &Program, h: HandlerId, name: &str, span: spec_lang_syntax::Span) -> Diag {
    let info = &prog.handler(h).info;
    let named = |p: &Pretend| format!("`{}`", p.info.name);
    let ready: Vec<String> = prog.ready_pretends(h).into_iter().map(|p| named(prog.pretend(p))).collect();
    let all: Vec<String> = prog.pretends.iter().filter(|p| p.handler == h).map(named).collect();
    let (what, choices) = match (ready.as_slice(), all.as_slice()) {
        (_, []) => {
            let what = format!("`{name}`: `{}` has no pretend for handler `{}`", prog.declared_by(info), info.name);
            return Diag::error("E-UNSUPPORTED", span, what);
        }
        ([], _) => ("no pretend answers unasked", all),
        _ => ("more than one pretend could answer", ready),
    };
    Diag::error("E-NAME-AMBIG", span, format!("`{name}`: {what}, and the test names none"))
        .with_expected(format!("`@given(...)` with {}", choices.join(" or ")), "none")
}
