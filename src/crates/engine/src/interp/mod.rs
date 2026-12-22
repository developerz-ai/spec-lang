//! The interpreter: one program, one world, and what evaluation may still spend.

mod call;
mod effect;
mod rule;
mod start;

use crate::error::Halted;
use crate::eval::Env;
use crate::value::{Failure, Value};
use crate::world::World;
use spec_lang_diag::{Diag, Severity};
use spec_lang_ir::*;
use spec_lang_types::Typed;
use spec_lang_world::{Record, stack};
use std::rc::Rc;

/// The default evaluation budget per run: steps of the evaluator.
pub const DEFAULT_BUDGET: u64 = 20_000_000;

/// How a rule call ended.
#[derive(Clone, Debug)]
pub enum Outcome {
    Ok(Value),
    /// Refused with a failure; the world is unchanged.
    Refused(Rc<Failure>),
}

/// One interpreter over one program and one world.
#[derive(Debug)]
pub struct Interp<'p> {
    pub prog: &'p Program,
    pub typed: &'p Typed,
    pub world: World,
    /// The state of each library handler's pretend (`pretend.slg`), by
    /// handler id; empty for a handler without one. Committed and rolled
    /// back with the world; a new interpreter starts it fresh.
    pub handlers: Vec<Vec<Value>>,
    consts: Vec<Option<Value>>,
    /// Evaluation steps left before `E-RUNTIME`.
    pub steps_left: u64,
    /// Evaluations that may still nest in this one, on this thread's stack.
    depth_left: u32,
    /// What the steps of a test gave, kept while somebody asks for it: a run starts it and takes it
    /// at its end, however it ends, and a fork has none.
    pub record: Option<Record>,
}

impl<'p> Interp<'p> {
    /// An interpreter at this one's world, with a full budget.
    pub fn fork(&self) -> Self {
        Interp {
            prog: self.prog,
            typed: self.typed,
            world: self.world.clone(),
            handlers: self.handlers.clone(),
            consts: self.consts.clone(),
            steps_left: DEFAULT_BUDGET,
            depth_left: stack::depth_limit(),
            record: None,
        }
    }

    pub(crate) fn tick(&mut self, span: spec_lang_syntax::Span) -> Halted<()> {
        if self.steps_left == 0 {
            return Err(
                Diag::error("E-RUNTIME", span, "the evaluation budget ran out (a loop that does not end?)").into()
            );
        }
        self.steps_left -= 1;
        Ok(())
    }

    /// Run `f` one evaluation deeper; past what the thread's stack holds it
    /// is `E-RUNTIME`.
    pub(crate) fn nest<T>(
        &mut self,
        span: Option<spec_lang_syntax::Span>,
        f: impl FnOnce(&mut Self) -> Halted<T>,
    ) -> Halted<T> {
        if self.depth_left == 0 {
            let d = Diag::new(Severity::Error, "E-RUNTIME", stack::too_deep());
            return Err(span.map_or(d.clone(), |s| d.with_span(s)).into());
        }
        self.depth_left -= 1;
        let r = f(self);
        self.depth_left += 1;
        r
    }

    pub(crate) fn state(&self, s: StateId, span: spec_lang_syntax::Span) -> Halted<Value> {
        let missing = || Diag::error("E-RUNTIME", span, "a state read before the world exists");
        Ok(self.world.states.get(s.index()).cloned().ok_or_else(missing)?)
    }

    pub(crate) fn constant(&mut self, c: ConstId) -> Halted<Value> {
        if let Some(v) = &self.consts[c.index()] {
            return Ok(v.clone());
        }
        let v = self.eval(&mut Env::default(), &self.prog.constant(c).value)?;
        self.consts[c.index()] = Some(v.clone());
        Ok(v)
    }

    /// Evaluate a closed expression (no locals): a `@given` value, a case input.
    pub fn eval_closed(&mut self, e: &Expr) -> Halted<Value> {
        self.eval(&mut Env::default(), e)
    }

    /// Evaluate an expression with locals: a law body with its parameters.
    pub fn eval_in(&mut self, env: &mut Env, e: &Expr) -> Halted<Value> {
        self.eval(env, e)
    }

    /// A [`Value::World`] of the current states.
    pub fn world_value(&self) -> Value {
        Value::World(Rc::new(self.world.clone()))
    }
}
