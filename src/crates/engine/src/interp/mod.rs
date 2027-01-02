//! The interpreter: one program, one world, and what evaluation may still spend.

mod call;
mod code;
mod constants;
mod effect;
mod install;
mod log;
pub(crate) mod recall;
mod rule;
mod shared;
mod start;

use crate::conform::Extents;
use crate::display::show_as;
use crate::error::{Halt, Halted, Missed};
use crate::eval::entries::Names;
use crate::eval::{Env, Room, too_large};
use crate::fill::Fills;
use crate::machine::Machine;
use crate::machine::still::Rings;
use crate::memo::Memos;
use crate::value::{Failure, Snapshot, Value};
use crate::watch::{Fuel, Watch};
use crate::world::World;
use code::Codes;
use constants::Constants;
use recall::Recall;
use shared::Shared;
use spec_lang_diag::{Diag, Limit, Severity};
use spec_lang_ir::*;
use spec_lang_types::{Labels, Typed};
use spec_lang_world::{Record, room, stack};
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;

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
    pub labels: &'p Labels,
    pub world: World,
    /// The state of each library handler's pretend (`pretend.slg`), by
    /// handler id; empty for a handler without one. Committed and rolled
    /// back with the world; a new interpreter starts it fresh.
    pub handlers: Vec<Vec<Value>>,
    /// Clock, queue, tasks and faults: the parts of a run that no world holds.
    pub machine: Machine,
    constants: Constants,
    fuel: Fuel,
    /// Evaluations that may still nest in this one, on this thread's stack.
    pub(crate) depth_left: u32,
    /// Which types can nest without an end.
    pub(crate) shapes: Rc<Shapes>,
    /// `self`, what a claim calls its value.
    pub(crate) itself: Name,
    /// What a variant without fields holds: one for all of them.
    pub(crate) nothing: Rc<[Value]>,
    /// Where the locals of calls that ended were kept, for the next ones.
    pub(crate) rooms: Vec<Room>,
    /// What is evaluated of the records, variants and tuples that are being made, each behind the one it is a part of.
    pub(crate) operands: Vec<Value>,
    /// Of each lambda, once somebody asks, whether its body can run where it is written ([`Interp::each`]).
    pub(crate) runs_in_place: Rc<[OnceCell<bool>]>,
    /// The calls whose answer is known, where somebody asks for that ([`Interp::recalls`]).
    pub(crate) recall: Option<Rc<Recall>>,
    /// The bodies that are run often, as closures, for the same calls ([`code`]).
    codes: Option<Rc<Codes>>,
    /// How many calls the tree is running because the closures came to trouble in them: everything in them is its own.
    trees: u32,
    /// The locals of the closures that run, and where those of the innermost begin.
    slots: Vec<Value>,
    base: usize,
    /// What a `return` in closures gives, until the body around it takes it.
    gave: Value,
    /// How large the values are that were held to a type that nests.
    pub(crate) extents: Extents,
    /// Where the records stand that flows are about.
    pub(crate) stands: Rc<[Stand]>,
    /// What the caller is called, where some state asks who they are.
    pub(crate) caller: Option<Name>,
    /// Of each `fn` with an `@access`, the states it sees only the rows of that its caller may read.
    pub(crate) queries: Rc<BTreeMap<FnId, BTreeSet<StateId>>>,
    /// What the steps of a test gave, kept while somebody asks for it: a run starts it and takes it
    /// at its end, however it ends, and a fork has none.
    pub record: Option<Record>,
    /// The place of the item at which the last `.all` or `.any` that stopped did so.
    pub(crate) stopped: usize,
    /// The last `c[k]` that failed and whose failure nothing has handled since.
    pub missed: Option<Missed>,
    /// Everything is run, also what was run before and is known to end the same; a fork does so too.
    pub runs_all: bool,
    /// Who notes which way each choice goes; a fork tells the same one.
    pub watch: Option<Rc<Watch>>,
    /// What stands at the holes, while somebody looks for what could; a fork has the same.
    pub fills: Option<Arc<Fills>>,
    /// What the note of the rule that runs names, while it has to ask.
    pub(crate) names: Option<Names<'p>>,
    /// The results that a `fn` with `@memo` keeps; a fork has none.
    pub(crate) memos: Memos,
    /// Of an evaluation that got too deep, the calls that it was in, the innermost first, until one comes again.
    pub(crate) deep: Option<Vec<(DeclRef, spec_lang_syntax::Span)>>,
    /// The timers of the program, and when each is due next; a fork has the same.
    pub(crate) rings: Rc<Rings<'p>>,
}

impl<'p> Interp<'p> {
    /// An interpreter at this one's world, with a full budget.
    pub fn fork(&self) -> Self {
        Interp {
            prog: self.prog,
            typed: self.typed,
            labels: self.labels,
            world: self.world.clone(),
            handlers: self.handlers.clone(),
            machine: self.machine.fork(),
            constants: self.constants.clone(),
            fuel: Fuel::of(self.watch.as_deref()),
            depth_left: stack::depth_limit(),
            shapes: self.shapes.clone(),
            itself: self.itself,
            nothing: self.nothing.clone(),
            rooms: Vec::new(),
            operands: Vec::new(),
            runs_in_place: self.runs_in_place.clone(),
            recall: self.recall.clone(),
            codes: self.codes.clone(),
            trees: 0,
            slots: Vec::new(),
            base: 0,
            gave: Value::Unit,
            extents: Extents::default(),
            stands: self.stands.clone(),
            caller: self.caller,
            queries: self.queries.clone(),
            record: None,
            stopped: 0,
            missed: None,
            runs_all: self.runs_all,
            watch: self.watch.clone(),
            fills: self.fills.clone(),
            names: None,
            memos: Memos::new(),
            deep: None,
            rings: self.rings.clone(),
        }
    }

    /// A fork for what is no part of a run: nobody hears of it, and its steps count for nobody.
    pub fn aside(&self) -> Self {
        Interp { watch: None, fuel: Fuel::of(None), ..self.fork() }
    }

    /// The same, with so many steps and no more: what somebody tries may take for ever.
    pub fn at_most(self, steps: u64) -> Self {
        Interp { fuel: Fuel::no_more_than(steps), ..self }
    }

    /// `v`, the value of what stands at `at`, for a reader.
    pub fn told(&self, at: spec_lang_syntax::Span, v: &Value) -> String {
        show_as(self.prog, self.labels.at(at), v)
    }

    /// A choice was `v`, when that is a Bool.
    pub(crate) fn went(&self, at: spec_lang_syntax::Span, v: &Value) {
        if let (Some(watch), Value::Bool(yes)) = (&self.watch, v) {
            watch.went(at, *yes);
        }
    }

    /// What a check waits for at `at` was there, or was not.
    pub(crate) fn premise(&self, at: spec_lang_syntax::Span, met: bool) {
        if let Some(watch) = &self.watch {
            watch.premise(at, met);
        }
    }

    pub(crate) fn tick(&mut self, span: spec_lang_syntax::Span) -> Halted<()> {
        if self.fuel.spend(1) { Ok(()) } else { Err(self.fuel.ran_out(span).into()) }
    }

    /// Pay for `n` values that are made at once, a step for each, before they are.
    pub(crate) fn pays_for(&self, n: u64, span: spec_lang_syntax::Span) -> Halted<()> {
        if self.fuel.spend(n) { Ok(()) } else { Err(self.fuel.ran_out(span).into()) }
    }

    /// Spend so many steps, each nested in the one before it, on what is only looked at. `false`, and nothing is spent,
    /// where they would not come to their end, and while a constant is made, which counts how deep it goes.
    pub(crate) fn looks(&self, steps: u32) -> bool {
        self.looks_as_deep_as(steps) && self.fuel.spend(steps.into())
    }

    /// Whether there is so much depth left, and nobody counts how deep it goes.
    pub(crate) fn looks_as_deep_as(&self, levels: u32) -> bool {
        levels <= self.depth_left && !self.constants.is_making()
    }

    /// The steps of making a value that is whole texts and collections put together: by their size.
    pub(crate) fn pay(&mut self, made: &Value, span: spec_lang_syntax::Span) -> Halted<()> {
        let is_text = matches!(made, Value::Text(_) | Value::Bytes(_));
        let steps = room::cost(made.size_of_copy(), is_text).map_err(|why| too_large(span, why))?;
        if steps == 0 || self.fuel.spend(steps + 1) { Ok(()) } else { Err(self.fuel.ran_out(span).into()) }
    }

    /// Evaluation steps left before `E-RUNTIME`.
    pub fn steps_left(&self) -> u64 {
        self.fuel.left.get()
    }

    /// Those it has taken.
    pub fn steps_taken(&self) -> u64 {
        self.fuel.full - self.fuel.left.get()
    }

    /// Run `f` one evaluation deeper; past what the thread's stack holds it
    /// is `E-RUNTIME`.
    pub(crate) fn nest<T>(
        &mut self,
        span: Option<spec_lang_syntax::Span>,
        f: impl FnOnce(&mut Self) -> Halted<T>,
    ) -> Halted<T> {
        if self.depth_left == 0 {
            return Err(self.too_deep(span));
        }
        self.depth_left -= 1;
        self.constants.goes_to(self.depth_left);
        let r = f(self);
        self.depth_left += 1;
        r
    }

    pub(crate) fn too_deep(&mut self, span: Option<spec_lang_syntax::Span>) -> Halt {
        self.deep = Some(Vec::new());
        let d = Diag::new(Severity::Error, "E-RUNTIME", stack::too_deep()).with_limit(Limit::Depth);
        span.map_or(d.clone(), |s| d.with_span(s)).into()
    }

    pub(crate) fn state(&self, s: StateId, span: spec_lang_syntax::Span) -> Halted<Value> {
        let missing = || Diag::error("E-RUNTIME", span, "a state read before the world exists");
        Ok(self.world.states.get(s.index()).cloned().ok_or_else(missing)?)
    }

    /// Evaluate a closed expression (no locals): a `@given` value, a case input.
    pub fn eval_closed(&mut self, e: &Expr) -> Halted<Value> {
        self.eval(&mut Env::default(), e)
    }

    /// Evaluate an expression with locals: a law body with its parameters.
    pub fn eval_in(&mut self, env: &mut Env, e: &Expr) -> Halted<Value> {
        self.eval_often(env, e)
    }

    /// The world as it is now, as the `index`-th of a trace.
    pub fn world_value(&self, index: u32) -> Value {
        Value::World(Rc::new(Snapshot { world: self.world.clone(), index }))
    }
}
