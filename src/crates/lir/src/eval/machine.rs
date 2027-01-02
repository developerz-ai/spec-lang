//! One evaluator over one world: calls, atomic rules, effects.

use super::asked::Notes;
use super::conform::{Found, Parts};
use super::heard::{Callee, Heard};
use super::kernel::{Around, Faults};
use super::value::{Failure, Value, World};
use crate::node::Expr;
use crate::program::*;
use crate::ty::{ClaimId, LTy};
use spec_lang_diag::{Diag, Limit, Severity};
use spec_lang_ir::{ConstId, FnId, HandlerId, PretendId, RuleId, StateId};
use spec_lang_syntax::Span;
use spec_lang_world::table::Table;
use spec_lang_world::{Memo, Record, Walk, room, stack};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// What the message of a check begins with that no printed program makes: `tests/agree.rs` looks for it.
pub(crate) const TRUSTED: &str = "trusted";

/// Evaluation steps a machine may take before `E-RUNTIME`.
pub const BUDGET: u64 = 20_000_000;
/// So many steps of what stands in a declaration of the kernel are one.
const KERNEL: u64 = 10;

/// Why evaluation did not give a value.
#[derive(Clone, Debug)]
pub enum Halt<'l> {
    /// A language failure: handled by `else`, a rule's refusal.
    Fail(Rc<Failure<'l>>),
    /// Evaluation stopped: never handled.
    Fatal(Box<Diag>),
    /// A test check did not hold.
    Check(Box<Diag>),
    /// A `?hole` (`F-BLOCKED`) or a foreign body (`B-FOREIGN`).
    Blocked(Box<Diag>),
    /// Of the body of a task: this pass over it ends here. Never handled inside of it.
    Pass(PassEnd<'l>),
    /// What a law asks of the time after a trace is neither shown nor ruled out. Only the judge of the law handles it.
    Open,
}

/// Why a pass over a task ended before its body did.
#[derive(Clone, Debug)]
pub enum PassEnd<'l> {
    /// The next step is not for this pass, or the process stopped: the run goes on from its journal.
    Paused,
    /// Nothing is left to do before one of these runs has ended, or before `until`.
    Held { on: Vec<Value<'l>>, until: Option<i128> },
    /// `@within(d, over: stop)`: the attempt ends well.
    Enough,
    /// `@within(d, over: refuse)`: the attempt fails.
    Overrun,
}

impl PassEnd<'_> {
    /// It reached somebody who runs no task.
    pub(super) fn outside(&self) -> Diag {
        Diag::new(Severity::Error, "E-RUNTIME", "a step of a task outside of a run")
    }
}

/// [`Halt::Open`] where no law is judged.
pub(super) fn open() -> Diag {
    Diag::new(Severity::Error, "E-RUNTIME", "a question about the time after a trace outside of a law over one")
}

pub type Halted<'l, T> = Result<T, Halt<'l>>;

impl<'l> Halt<'l> {
    pub fn fail(name: &str) -> Self {
        Halt::Fail(Rc::new(Failure { name: name.to_string(), data: Vec::new() }))
    }
    pub fn missing() -> Self {
        Halt::fail("Missing")
    }
}

impl From<Diag> for Halt<'_> {
    fn from(d: Diag) -> Self {
        Halt::Fatal(Box::new(d))
    }
}

pub(crate) fn runtime<'l>(span: Span, msg: impl Into<String>) -> Halt<'l> {
    Diag::error("E-RUNTIME", span, msg).into()
}

pub(crate) fn mismatch<'l>(span: Span, msg: impl Into<String>) -> Halt<'l> {
    Diag::error("E-TYPE-MISMATCH", span, msg).into()
}

/// After the name of a local whose value was taken.
#[cfg(test)]
const TAKEN: &str = " taken";

/// No step is left.
pub(crate) fn too_long<'l>(span: Span) -> Halt<'l> {
    let what = "the evaluation budget ran out (a loop that does not end?)";
    Diag::error("E-RUNTIME", span, what).with_limit(Limit::Steps).into()
}

/// The value is larger than any may be: `why`.
pub(crate) fn too_large<'l>(span: Span, why: &str) -> Halt<'l> {
    Diag::error("E-RUNTIME", span, why).with_limit(Limit::Size).into()
}

/// Locals, innermost last.
#[derive(Clone, Debug, Default)]
pub struct Env<'l> {
    pub(crate) vars: Vec<(Rc<str>, Value<'l>)>,
}

impl<'l> Env<'l> {
    pub fn push(&mut self, name: &str, v: Value<'l>) {
        self.vars.push((Rc::from(name), v));
    }
    pub fn get(&self, name: &str) -> Option<&Value<'l>> {
        self.vars.iter().rev().find(|(n, _)| &**n == name).map(|(_, v)| v)
    }
    pub(crate) fn set(&mut self, name: &str, v: Value<'l>) -> bool {
        #[cfg(test)]
        if let Some(slot) = self.vars.iter_mut().rev().find(|(n, _)| n.strip_suffix(TAKEN) == Some(name)) {
            slot.0 = Rc::from(name);
        }
        match self.vars.iter_mut().rev().find(|(n, _)| &**n == name) {
            Some(slot) => {
                slot.1 = v;
                true
            }
            None => false,
        }
    }
    /// Its value; until it is assigned again, a read finds nothing under its name.
    #[cfg(test)]
    pub(crate) fn take(&mut self, name: &str) -> Option<Value<'l>> {
        let slot = self.vars.iter_mut().rev().find(|(n, _)| &**n == name)?;
        slot.0 = Rc::from(format!("{name}{TAKEN}"));
        Some(slot.1.clone())
    }
    pub(crate) fn mark(&self) -> usize {
        self.vars.len()
    }
    pub(crate) fn truncate(&mut self, m: usize) {
        self.vars.truncate(m);
    }
}

/// What a call that ends without a value leaves as it was.
#[derive(Debug)]
pub(super) struct Saved<'l> {
    world: Vec<Value<'l>>,
    handlers: Vec<Vec<Value<'l>>>,
}

/// How a statement ended.
#[derive(Debug)]
pub enum Flow<'l> {
    Normal,
    Return(Value<'l>),
}

/// Who answers for a handler.
#[derive(Clone, Debug, PartialEq)]
struct Installed<'l> {
    pretend: PretendId,
    /// What it was told, its defaults filled in.
    told: Vec<Value<'l>>,
    /// What it held when it began.
    begins: Vec<Value<'l>>,
}

/// What the handlers were told and hold, and what is to go wrong and has not yet: no part of a world, and with it the
/// end of a test, from which another one starts. A record (`Pretend::records`) is as it began.
#[derive(Clone, Debug)]
pub(crate) struct Answering<'l> {
    /// For each the pretend that answers, with what that is told, and what it holds.
    handlers: Vec<(Option<Installed<'l>>, Vec<Value<'l>>)>,
    faults: Faults,
}

/// What stands becomes what another run ended with, where that is not what it `began` with. False: both changed it, and
/// not to the same.
fn takes<T: PartialEq + Clone>(stands: &mut T, end: &T, began: &T) -> bool {
    if end == began || end == stands {
        return true;
    }
    let is_free = stands == began;
    if is_free {
        stands.clone_from(end);
    }
    is_free
}

/// The evaluator: a program, a world, the handlers' pretend state.
/// By file, first and last byte.
type Place = (u32, u32, u32);

fn place(at: Span) -> Place {
    (at.file.0, at.lo, at.hi)
}

/// Where a run came.
#[derive(Debug, Default)]
pub struct Trail {
    /// What had a value, or was done.
    pub past: BTreeSet<Place>,
    /// The operations that failed, and with what, also where that was handled. Not a `fail` that is said, by the text or by
    /// what the lowering puts before a write that an `@access` may refuse: it stands at the place of the write, and is the
    /// answer of none of its operations.
    pub failed: BTreeSet<(Place, String)>,
    fails: Failing,
    /// The bodies that the run is in. The default of a parameter is worked out before the body it is for.
    depth: u32,
}

/// What has just failed, while what is around it goes on failing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Failing {
    #[default]
    Nothing,
    /// A `fail`.
    Said,
    At(FailedAt),
}

/// The operation that failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FailedAt {
    pub place: Place,
    /// In something that is called, and not in the call that was asked for.
    pub is_below: bool,
}

impl Trail {
    /// The operation that ended a run that ended with a failure: none where that was a `fail` that is said.
    pub fn failed_at(&self) -> Option<FailedAt> {
        if let Failing::At(at) = self.fails { Some(at) } else { None }
    }
}

#[derive(Debug)]
pub struct Machine<'l> {
    pub lir: &'l Lir,
    /// Every state, by `StateId`.
    pub world: Vec<Value<'l>>,
    /// Each handler's pretend state, by `HandlerId`.
    pub handlers: Vec<Vec<Value<'l>>>,
    /// The pretend that answers for each handler, and what it was told.
    installed: Vec<Option<Installed<'l>>>,
    consts: Vec<Option<Value<'l>>>,
    steps_left: u64,
    /// The steps of what the body that is evaluated now has called, at their own price.
    called: u64,
    /// It is one of many short runs. There the numbers of a range made a list count as steps too, and those of the kernel as
    /// any other: what they are to bound is time.
    is_short: bool,
    /// Evaluations that may still nest in this one, on this thread's stack.
    depth_left: u32,
    /// What the steps of a test gave, kept while somebody asks for it: a run starts it and takes it
    /// at its end, however it ends, and a fork has none.
    pub(crate) record: Option<Record>,
    /// Who evaluates, what a test asked to go wrong, what a trace sees (`kernel.rs`).
    pub(super) around: Around<'l>,
    /// Where its runs write down what a check waits for; its forks write there too.
    pub(crate) notes: Rc<Notes>,
    /// What draws the types with a pattern, by their claim, for those drawn so far; its forks have them too.
    walks: Rc<RefCell<BTreeMap<ClaimId, Rc<Walk>>>>,
    /// The calls of a run, kept while somebody listens (`heard.rs`); a fork has none.
    pub(super) heard: Option<Box<Heard<'l>>>,
    /// Where a run came, kept while somebody asks for it; a fork has none.
    pub trail: Option<Trail>,
    /// The place of the item at which the last `list.all` or `list.any` that stopped did so.
    pub(super) stopped: usize,
    /// The values that were held to their types already (`conform.rs`).
    pub(super) found: Found<'l>,
    pub(super) parts: Parts<'l>,
    /// The results that a `fn` with `@memo` keeps; a fork has none.
    memos: BTreeMap<FnId, Memo<Vec<Value<'l>>, Value<'l>>>,
    /// Reads that take the value out of the local: how the test of [`crate::facts::LastReads`] sees one that is wrong.
    #[cfg(test)]
    pub(crate) last: Option<Rc<crate::facts::LastReads<'l>>>,
    /// The `var`s that own their collection: how the test of [`crate::facts::Grown`] sees one that somebody shares.
    #[cfg(test)]
    pub(crate) grown: Option<Rc<crate::facts::Grown>>,
}

impl<'l> Machine<'l> {
    /// A machine without a world: for what reads no state and asks no handler, as a constant.
    pub fn nowhere(lir: &'l Lir) -> Self {
        Machine {
            lir,
            world: Vec::new(),
            handlers: vec![Vec::new(); lir.handlers.len()],
            installed: vec![None; lir.handlers.len()],
            consts: vec![None; lir.consts.len()],
            steps_left: BUDGET,
            called: 0,
            is_short: false,
            depth_left: stack::depth_limit(),
            record: None,
            around: Around::default(),
            notes: Rc::default(),
            walks: Rc::default(),
            heard: None,
            trail: None,
            stopped: 0,
            found: Found::default(),
            parts: Parts::default(),
            memos: BTreeMap::new(),
            #[cfg(test)]
            last: None,
            #[cfg(test)]
            grown: None,
        }
    }

    /// A machine at the initial world.
    pub fn new(lir: &'l Lir) -> Halted<'l, Self> {
        let mut m = Machine::nowhere(lir);
        let mut states = Vec::new();
        for s in &lir.states {
            let v = match &s.init {
                Some(e) => m.eval(&mut Env::default(), e)?,
                None => m.empty_of(&s.ty).ok_or_else(|| {
                    Diag::error(
                        "E-TYPE-MISMATCH",
                        s.info.span,
                        "a state that is not a collection or an Option needs an initial value",
                    )
                    .with_decl(s.info.qualified.clone())
                })?,
            };
            states.push(v);
        }
        for (i, s) in lir.states.iter().enumerate() {
            if let Some(reason) = m.conform(&states[i], &s.check, set_of(&s.info.labels))? {
                return Err(Diag::error(
                    "E-CLAIM",
                    s.info.span,
                    format!("the initial value breaks its type: {reason}"),
                )
                .with_decl(s.info.qualified.clone())
                .into());
            }
        }
        m.world = states;
        for own in lir.handlers.iter().filter_map(|h| h.pretend) {
            m.install(own, vec![None; lir.pretends[own.index()].config.len()])?;
        }
        Ok(m)
    }

    /// What draws a type with this claim, where a pattern says which texts it leaves.
    pub(super) fn walk(&self, claim: ClaimId) -> Option<Rc<Walk>> {
        let texts = self.lir.claim(claim).texts.as_ref()?;
        let mut walks = self.walks.borrow_mut();
        Some(walks.entry(claim).or_insert_with(|| Rc::new(Walk::new(texts.clone()))).clone())
    }

    /// A machine at this one's world, with a full budget.
    pub fn fork(&self) -> Self {
        Machine {
            lir: self.lir,
            world: self.world.clone(),
            handlers: self.handlers.clone(),
            installed: self.installed.clone(),
            consts: self.consts.clone(),
            steps_left: BUDGET,
            called: 0,
            is_short: false,
            depth_left: stack::depth_limit(),
            record: None,
            around: Around { faults: self.around.faults, ..Around::default() },
            notes: self.notes.clone(),
            walks: self.walks.clone(),
            heard: None,
            trail: None,
            stopped: 0,
            found: Found::default(),
            parts: Parts::default(),
            memos: BTreeMap::new(),
            #[cfg(test)]
            last: self.last.clone(),
            #[cfg(test)]
            grown: self.grown.clone(),
        }
    }

    /// The same for one of many short runs: with so many steps, and no list longer than that made of a range.
    pub fn fork_within(&self, steps: u64) -> Self {
        self.fork().within(steps)
    }

    pub fn steps_left(&self) -> u64 {
        self.steps_left
    }

    pub(super) fn within(self, steps: u64) -> Self {
        Machine { steps_left: steps, is_short: true, ..self }
    }

    /// Whether a range of so many numbers is too long for what is left of a short run.
    pub(crate) fn has_room(&self, items: i128) -> bool {
        !self.is_short || items < i128::from(self.steps_left)
    }

    /// The value a state "starts empty" with.
    pub fn empty_of(&self, ty: &LTy) -> Option<Value<'l>> {
        match ty {
            LTy::Map(..) => Some(Value::Map(Table::default())),
            LTy::Set(_) => Some(Value::Set(Rc::new(BTreeSet::new()))),
            LTy::List(_) => Some(Value::list(Vec::new())),
            LTy::Option(_) => Some(self.none()),
            _ => None,
        }
    }

    pub(crate) fn none(&self) -> Value<'l> {
        Value::Variant(self.lir.option_type, spec_lang_ir::NONE_TAG, Rc::new(Vec::new()))
    }

    pub(crate) fn some(&self, v: Value<'l>) -> Value<'l> {
        Value::Variant(self.lir.option_type, spec_lang_ir::SOME_TAG, Rc::new(vec![v]))
    }

    pub(crate) fn option(&self, v: Option<Value<'l>>) -> Value<'l> {
        match v {
            Some(x) => self.some(x),
            None => self.none(),
        }
    }

    /// An expression has its value, a statement is done.
    pub(super) fn got_past(&mut self, at: Span) {
        if let Some(trail) = &mut self.trail {
            trail.past.insert(place(at));
        }
        self.handled();
    }

    /// What fails after this is something else.
    pub(super) fn handled(&mut self) {
        if let Some(trail) = &mut self.trail {
            trail.fails = Failing::Nothing;
        }
    }

    /// An expression has no value, or a statement is not done. It fails there, unless something inside of it has.
    /// `is_said`: it is a `fail`.
    pub(super) fn ends_at(&mut self, at: Span, halt: &Halt<'l>, is_said: bool) {
        if let (Some(trail), Halt::Fail(f)) = (&mut self.trail, halt)
            && trail.fails == Failing::Nothing
        {
            let failed = FailedAt { place: place(at), is_below: trail.depth > 1 };
            trail.fails = if is_said { Failing::Said } else { Failing::At(failed) };
            if !is_said {
                trail.failed.insert((place(at), f.name.clone()));
            }
        }
    }

    pub(crate) fn tick(&mut self, span: Span) -> Halted<'l, ()> {
        if self.steps_left == 0 {
            return Err(too_long(span));
        }
        self.steps_left -= 1;
        Ok(())
    }

    /// The steps of making a value that is whole texts and collections put together: by their size.
    pub(crate) fn pay(&mut self, made: &Value<'l>, span: Span) -> Halted<'l, ()> {
        let is_text = matches!(made, Value::Text(_) | Value::Bytes(_));
        let steps = room::cost(made.size_of_copy(), is_text).map_err(|why| too_large(span, why))?;
        self.steps_left = self.steps_left.saturating_sub(steps);
        if steps > 0 { self.tick(span) } else { Ok(()) }
    }

    /// Run `f` one evaluation deeper; past what the thread's stack holds it
    /// is `E-RUNTIME`.
    pub(crate) fn nest<T>(&mut self, span: Option<Span>, f: impl FnOnce(&mut Self) -> Halted<'l, T>) -> Halted<'l, T> {
        if self.depth_left == 0 {
            let d = Diag::new(Severity::Error, "E-RUNTIME", stack::too_deep()).with_limit(Limit::Depth);
            return Err(span.map_or(d.clone(), |s| d.with_span(s)).into());
        }
        self.depth_left -= 1;
        let r = f(self);
        self.depth_left += 1;
        r
    }

    pub(crate) fn state(&self, s: StateId, span: Span) -> Halted<'l, Value<'l>> {
        self.world.get(s.index()).cloned().ok_or_else(|| runtime(span, "a state read before the world exists"))
    }

    pub fn constant(&mut self, c: ConstId) -> Halted<'l, Value<'l>> {
        if let Some(v) = &self.consts[c.index()] {
            return Ok(v.clone());
        }
        let v = self.eval(&mut Env::default(), &self.lir.constant(c).value)?;
        self.consts[c.index()] = Some(v.clone());
        Ok(v)
    }

    /// The prologue: defaults filled in order, then every parameter conformed.
    pub(crate) fn prologue(
        &mut self,
        decl: &Info,
        params: &'l [Param],
        args: Vec<Option<Value<'l>>>,
    ) -> Halted<'l, Env<'l>> {
        self.bind(Env::default(), decl.span, &decl.qualified, params, args)
    }

    /// [`Self::prologue`] behind what `env` holds.
    fn bind(
        &mut self,
        mut env: Env<'l>,
        span: Span,
        decl: &str,
        params: &'l [Param],
        args: Vec<Option<Value<'l>>>,
    ) -> Halted<'l, Env<'l>> {
        let mut vals = Vec::new();
        for (p, a) in params.iter().zip(args) {
            let v = match (a, &p.default) {
                (Some(v), _) => v,
                (None, Some(d)) => self.eval(&mut env, d)?,
                (None, None) => {
                    return Err(Diag::error("E-TYPE-ARITY", span, format!("missing argument `{}`", p.name)).into());
                }
            };
            env.push(&p.name, v.clone());
            vals.push(v);
        }
        for (p, v) in params.iter().zip(&vals) {
            if let Some(reason) = self.conform(v, &p.check, set_of(&p.labels))? {
                let what = if p.trusted { format!("{TRUSTED} argument") } else { "argument".into() };
                return Err(Diag::error("E-CLAIM", span, format!("{what} `{}`: {reason}", p.name))
                    .with_decl(decl)
                    .into());
            }
        }
        Ok(env)
    }

    /// `@given(Late(by: 3))`: this pretend answers for its handler from here on, at its starting state.
    pub(crate) fn install(&mut self, id: PretendId, args: Vec<Option<Value<'l>>>) -> Halted<'l, ()> {
        let Pretend { name, span, handler, config, state, records: _, arms: _ } = &self.lir.pretends[id.index()];
        let values = |env: &Env<'l>, of: &[Param]| of.iter().filter_map(|p| env.get(&p.name).cloned()).collect();
        let env = self.bind(Env::default(), *span, name, config, args)?;
        let told = values(&env, config);
        let env = self.bind(env, *span, name, state, vec![None; state.len()])?;
        let begins = values(&env, state);
        self.handlers[handler.index()].clone_from(&begins);
        self.installed[handler.index()] = Some(Installed { pretend: id, told, begins });
        Ok(())
    }

    pub(crate) fn answering(&self) -> Answering<'l> {
        let goes_on = |(installed, holds): (&Option<Installed<'l>>, &Vec<Value<'l>>)| {
            let mut holds = holds.clone();
            if let Some(Installed { pretend, begins, .. }) = installed {
                let records = &self.lir.pretends[pretend.index()].records;
                let of_records = holds.iter_mut().zip(begins).zip(records).filter(|(_, is_record)| **is_record);
                of_records.for_each(|((v, begins), _)| v.clone_from(begins));
            }
            (installed.clone(), holds)
        };
        Answering {
            handlers: self.installed.iter().zip(&self.handlers).map(goes_on).collect(),
            faults: self.around.faults,
        }
    }

    /// The handlers are as they were at the `end` of another run, and what was still to go wrong is; not those that a
    /// `@given` names a pretend for, `own`. False where something was told here too and says otherwise. `began`: the
    /// beginning of every run.
    #[must_use]
    pub(crate) fn take_over(&mut self, end: &Answering<'l>, began: &Answering<'l>, own: &[HandlerId]) -> bool {
        let mut stands = self.answering();
        let handlers = stands.handlers.iter_mut().zip(end.handlers.iter().zip(&began.handlers));
        let agree = (0..)
            .map(HandlerId)
            .zip(handlers)
            .filter(|(h, _)| !own.contains(h))
            .all(|(_, (stands, (end, began)))| takes(stands, end, began))
            && takes(&mut stands.faults, &end.faults, &began.faults);
        (self.installed, self.handlers) = stands.handlers.into_iter().unzip();
        self.around.faults = stands.faults;
        agree
    }

    /// `trusted`: a printer leaves this check out.
    pub(crate) fn epilogue(
        &mut self,
        decl: &Info,
        check: &Option<crate::ty::DTy>,
        trusted: bool,
        v: &Value<'l>,
    ) -> Halted<'l, ()> {
        if let Some(ty) = check
            && let Some(reason) = self.conform(v, ty, set_of(&decl.labels))?
        {
            return Err(Diag::error(
                "E-CLAIM",
                decl.span,
                format!("the {}result: {reason}", if trusted { format!("{TRUSTED} ") } else { String::new() }),
            )
            .with_decl(decl.qualified.clone())
            .into());
        }
        Ok(())
    }

    fn foreign(decl: &Info, x: &Extern) -> Halt<'l> {
        let written =
            format!("foreign {} \"{}{}{}\"", x.lang, x.library, if x.library.is_empty() { "" } else { "#" }, x.symbol);
        Halt::Blocked(Box::new(
            Diag::new(
                Severity::Blocked,
                "B-FOREIGN",
                format!("reached {}, which is {written}: only a backend runs it", decl.qualified),
            )
            .with_span(decl.span)
            .with_expected("a body the interpreter runs", written),
        ))
    }

    pub fn call_fn(&mut self, f: FnId, args: Vec<Option<Value<'l>>>) -> Halted<'l, Value<'l>> {
        let d = self.lir.func(f);
        let mut env = self.prologue(&d.info, &d.params, args)?;
        self.is_called(Callee::Fn(f), &env);
        self.guards(&mut env, &d.guards)?;
        self.owes(&mut env, &d.info, &d.params, &d.pre)?;
        let args = d.memo.map(|_| env.vars.iter().map(|(_, v)| v.clone()).collect::<Vec<_>>());
        if let Some(args) = &args
            && let Some(kept) = self.memos.get(&f).and_then(|m| m.get(args))
        {
            return Ok(kept.clone());
        }
        self.before(&mut env, &d.info, &d.olds)?;
        let body = Self::body(&d.info, &d.body)?;
        let v = self.evaluated(&d.info, &mut env, body, false)?;
        self.epilogue(&d.info, &d.result_check, d.result_trusted, &v)?;
        self.promised(&mut env, &d.info, &d.params, &d.post, &v)?;
        if let (Some(size), Some(args)) = (d.memo, args) {
            self.memos.entry(f).or_insert_with(|| Memo::new(size)).keep(args, v.clone());
        }
        Ok(v)
    }

    /// The body of a declaration. What stands in one of the kernel costs a part of what stands in the program, so that
    /// whoever keeps it busy hears that ([`super::follows`]) before the budget is out; what grows with the runs costs more
    /// all the same. What it calls has its own price: a rule of the kernel this one, once, and a `fn` of the program all.
    fn evaluated(&mut self, of: &Info, env: &mut Env<'l>, body: &'l Expr, is_part: bool) -> Halted<'l, Value<'l>> {
        let (before, around) = (self.steps_left, std::mem::take(&mut self.called));
        let v = self.eval_body(env, body, is_part);
        let mut own = before - self.steps_left - self.called;
        if !self.is_short && self.kernel().is_some_and(|k| self.lir.rule(k.take).info.module == of.module) {
            own = own.div_ceil(KERNEL);
        }
        let all = self.called + own;
        (self.steps_left, self.called) = (before - all, around + all);
        v
    }

    /// A rule call that joins whatever commit it is in. On any halt the world and the
    /// handlers' state are restored to what they were before the call, also
    /// for a rule called inside a rule whose failure the caller handles
    /// (`inner(x) else v`: card, How it runs 1). What it calls joins the same commit.
    pub(super) fn joined(&mut self, r: RuleId, args: Vec<Option<Value<'l>>>) -> Halted<'l, Value<'l>> {
        let saved = self.saved();
        let frame = std::mem::replace(&mut self.around.frame, super::kernel::Frame::Rule);
        let result = self.rule_body(r, args);
        self.around.frame = frame;
        if result.is_err() {
            self.back(saved);
        }
        result
    }

    pub(super) fn saved(&self) -> Saved<'l> {
        Saved { world: self.world.clone(), handlers: self.handlers.clone() }
    }

    pub(super) fn back(&mut self, saved: Saved<'l>) {
        (self.world, self.handlers) = (saved.world, saved.handlers);
    }

    pub(super) fn rule_body(&mut self, r: RuleId, args: Vec<Option<Value<'l>>>) -> Halted<'l, Value<'l>> {
        let d = self.lir.rule(r);
        let mut env = self.prologue(&d.info, &d.params, args)?;
        self.is_called(Callee::Rule(r), &env);
        if let Some(r) = &d.replay {
            return Err(Diag::unsupported(r.key.span, "`@idempotent`").into());
        }
        if self.around.traced.is_some() && self.around.bound.is_none() {
            self.around.bound = Some(env.vars.iter().map(|(_, v)| v.clone()).collect());
            self.around.owing = Some(r);
        }
        let (first, then) = d.around_pre();
        self.guards(&mut env, first)?;
        let answers_for = |of: RuleId| of == r && !d.pre.is_empty() || d.first_of == Some(of);
        let is_drawn = self.around.owing.take_if(|of| answers_for(*of)).is_some();
        let owed = self.owes(&mut env, &d.info, &d.params, &d.pre);
        // One that a condition breaks on its way is the condition's mistake.
        let is_own = |at: Option<Span>| d.pre.iter().any(|c| at == Some(c.span));
        self.around.unowed =
            is_drawn && matches!(&owed, Err(Halt::Fatal(e)) if e.code == "E-CLAIM-PRE" && is_own(e.span));
        owed?;
        self.guards(&mut env, then)?;
        self.before(&mut env, &d.info, &d.olds)?;
        let body = Self::body(&d.info, &d.body)?;
        let v = self.evaluated(&d.info, &mut env, body, d.first_of.is_some())?;
        self.epilogue(&d.info, &d.result_check, d.result_trusted, &v)?;
        self.promised(&mut env, &d.info, &d.params, &d.post, &v)?;
        Ok(v)
    }

    fn guards(&mut self, env: &mut Env<'l>, guards: impl IntoIterator<Item = &'l Guard>) -> Halted<'l, ()> {
        for g in guards {
            match self.eval(env, &g.cond) {
                Ok(Value::Bool(true)) => {}
                Ok(Value::Bool(false)) | Err(Halt::Fail(_)) => {
                    self.handled();
                    let data = self.eval_all(env, &g.error.args)?;
                    let refused = Halt::Fail(Rc::new(Failure { name: g.error.name.clone(), data }));
                    self.ends_at(g.span, &refused, true);
                    return Err(refused);
                }
                Ok(_) => return Err(mismatch(g.cond.span, "a guard condition is a Bool")),
                Err(h) => return Err(h),
            }
        }
        Ok(())
    }

    /// The body of what is called. `is_part`: it is what an `@idempotent` rule does for the first of its calls, and in one
    /// with it.
    fn eval_body(&mut self, env: &mut Env<'l>, body: &'l Expr, is_part: bool) -> Halted<'l, Value<'l>> {
        let deeper = self.trail.as_ref().is_some_and(|t| !is_part || t.depth == 0);
        if let Some(trail) = &mut self.trail {
            trail.depth += u32::from(deeper);
        }
        let v = self.eval(env, body);
        if let Some(trail) = &mut self.trail {
            trail.depth -= u32::from(deeper);
        }
        v
    }

    fn body(decl: &Info, body: &'l Body) -> Halted<'l, &'l Expr> {
        match body {
            Body::Expr(e) | Body::Machine(e) => Ok(e),
            Body::Extern(x) => Err(Self::foreign(decl, x)),
            Body::Template => Err(runtime(decl.span, "a generic declaration has no body of its own")),
        }
    }

    /// An operation of a handler, run by its pretend.
    pub(super) fn arm(
        &mut self,
        h: HandlerId,
        op: u32,
        name: &str,
        args: Vec<Value<'l>>,
        span: Span,
    ) -> Halted<'l, Value<'l>> {
        let handler = self.lir.handler(h);
        let (Some(Installed { pretend, told, .. }), Some(o)) =
            (self.installed[h.index()].clone(), handler.ops.get(op as usize))
        else {
            let what = format!("`{name}`: no pretend of handler `{}` answers", handler.name);
            return Err(Diag::error(self.lir.unanswered(h), span, what).into());
        };
        let pretend = &self.lir.pretends[pretend.index()];
        let Some(Some(arm)) = pretend.arms.get(op as usize) else {
            return Err(Diag::error("E-UNSUPPORTED", span, format!("`{name}`: its pretend has no arm")).into());
        };
        for (p, a) in o.params.iter().flatten().zip(&args) {
            if let Some(reason) = self.conform(a, &p.check, set_of(&p.labels))? {
                return Err(Diag::error("E-CLAIM", span, format!("argument `{}` of `{name}`: {reason}", p.name)).into());
            }
        }
        let mut env = Env::default();
        for (p, v) in pretend.config.iter().zip(told) {
            env.push(&p.name, v);
        }
        let state = self.handlers.get(h.index()).cloned().unwrap_or_default();
        for (p, v) in pretend.state.iter().zip(state) {
            env.push(&p.name, v);
        }
        for ((n, _), v) in arm.params.iter().zip(args) {
            env.push(n, v);
        }
        let v = self.eval(&mut env, &arm.body)?;
        let state: Vec<Value<'l>> = pretend.state.iter().filter_map(|p| env.get(&p.name).cloned()).collect();
        if let Some(slot) = self.handlers.get_mut(h.index()) {
            *slot = state;
        }
        Ok(v)
    }

    /// The current world as a value.
    pub fn world_value(&self) -> Value<'l> {
        Value::World(Rc::new(World { states: self.seen(), at: self.now(), index: 0 }))
    }
}
