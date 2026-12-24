//! What is evaluated often, made into closures once: the body of a `fn` ([`Interp::enter`]), a claim, and an expression of
//! a rule or a law ([`Interp::eval_often`]). Nothing goes through its tree again then. All of it only looks: at locals, at
//! states, at what it is given ([`super::recall::quiet`]).
//!
//! Nobody can tell. The closures know only how a body ends well, or with a failure of the language; the evaluation steps
//! they spend and the depth they need are those of the tree ([`make::Maker`]). Whatever else happens, too few steps, too
//! little depth, a number past 128 bits, a claim or a contract that does not hold, is [`Stop::Trouble`]: everything is put back as it
//! was, and the tree says what is wrong. So nothing that writes is made into closures: it would be done twice. A body with
//! one form that has no closure is the tree's as a whole.

mod check;
mod each;
mod expr;
mod make;
mod number;
mod pattern;
mod stmt;
#[cfg(test)]
mod tests;

use super::Interp;
use super::constants::Read;
use super::recall::{binds, is_quiet, writes};
use super::shared::Lookers;
use crate::error::{Halt, Halted};
use crate::eval::Env;
use crate::machine::Frame;
use crate::value::{Failure, Value};
use check::Check;
use make::{Branch, Maker};
use spec_lang_ir::visit::walk_expr;
use spec_lang_ir::{Body, ClaimId, Contract, Expr, ExprId, ExprKind, FnId, Name, PlaceRoot, Program};
use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;

/// A body whose closures come to trouble in one of so many calls is left to the tree, once there were enough to tell.
const SELDOM: u32 = 8;

/// How closures end that give nothing.
#[derive(Debug)]
pub(crate) enum Stop {
    /// A failure of the language. The steps up to it are spent.
    Fail(Rc<Failure>),
    /// Anything that the tree has to say.
    Trouble,
}

type Ran<T> = Result<T, Stop>;

/// What an expression has become.
type Op<T> = Box<dyn Fn(&mut Interp<'_>) -> Ran<T>>;

/// What the tree gave: a failure is one here too, and of all else it speaks again itself.
fn ran<T>(gave: Halted<T>) -> Ran<T> {
    gave.map_err(|halt| if let Halt::Fail(f) = halt { Stop::Fail(f) } else { Stop::Trouble })
}

/// A body, or the expression of a claim, with room for its locals.
pub(crate) struct Code {
    /// What each argument is asked, by its place.
    args: Vec<(usize, Check)>,
    /// Its `@pre`, each asked of the arguments.
    pre: Vec<Branch<bool>>,
    body: Branch<Value>,
    result: Option<Check>,
    /// Its `@post`, and the place that has the result for them.
    post: (usize, Vec<Branch<bool>>),
    /// How many places its locals take, the arguments first.
    size: usize,
    /// The depth that all of it may take.
    need: u32,
}

impl Code {
    fn run(&self, it: &mut Interp<'_>) -> Ran<Value> {
        for (slot, check) in &self.args {
            check.ask_slot(it, *slot, 0)?;
        }
        kept(it, &self.pre)?;
        let gave = self.body.run(it)?;
        self.result.iter().try_for_each(|check| check.ask(it, &gave, 0))?;
        let (slot, post) = &self.post;
        if !post.is_empty() {
            let at = it.base + slot;
            it.slots[at] = gave.clone();
            kept(it, post)?;
        }
        Ok(gave)
    }
}

/// Of a condition that does not hold, or has no answer, the tree speaks.
fn kept(it: &mut Interp<'_>, all: &[Branch<bool>]) -> Ran<()> {
    all.iter().try_for_each(|c| if let Ok(true) = c.run(it) { Ok(()) } else { Err(Stop::Trouble) })
}

/// The closures of one thread, for all runs of a check.
pub(crate) struct Codes {
    lookers: Lookers,
    /// The call at which a body is made into closures.
    often: u32,
    fns: Vec<Known>,
    claims: Vec<OnceCell<Option<Rc<Code>>>>,
    /// By [`ExprId`].
    exprs: RefCell<Vec<Option<Rc<Known<Often>>>>>,
}

/// An expression, and the locals around it that it reads: they are its arguments.
struct Often {
    code: Code,
    reads: Vec<Name>,
}

struct Known<T = Code> {
    calls: Cell<u32>,
    troubles: Cell<u32>,
    code: OnceCell<Option<Rc<T>>>,
}

impl<T> Default for Known<T> {
    fn default() -> Self {
        Known { calls: Cell::new(0), troubles: Cell::new(0), code: OnceCell::new() }
    }
}

impl<T> Known<T> {
    /// What `make` gives, once it is asked for as `often` as that, and as long as it does not come to trouble too often.
    fn get(&self, often: u32, make: impl FnOnce() -> Option<T>) -> Option<Rc<T>> {
        let calls = self.calls.get().saturating_add(1);
        self.calls.set(calls);
        let troubles = self.troubles.get();
        if calls < often || troubles >= SELDOM && troubles > calls / SELDOM {
            return None;
        }
        self.code.get_or_init(|| make().map(Rc::new)).clone()
    }

    fn has_trouble(&self) {
        self.troubles.set(self.troubles.get().saturating_add(1));
    }
}

impl std::fmt::Debug for Codes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let made = self.fns.iter().filter(|known| known.code.get().is_some()).count();
        f.debug_struct("Codes").field("made", &made).finish()
    }
}

impl Codes {
    /// Of what does more than look there are no closures.
    pub(super) fn new(p: &Program, lookers: Lookers, often: u32) -> Codes {
        Codes {
            lookers,
            often,
            fns: p.fns.iter().map(|_| Known::default()).collect(),
            claims: p.claims.iter().map(|_| OnceCell::new()).collect(),
            exprs: RefCell::default(),
        }
    }

    /// The closures of `f`, once it is called often.
    fn of(&self, it: &Interp<'_>, f: FnId) -> Option<Rc<Code>> {
        self.fns[f.index()].get(self.often, || self.lookers.quiet[f.index()].then(|| code_of(it, f))?)
    }

    fn expr(&self, e: ExprId) -> Rc<Known<Often>> {
        let mut exprs = self.exprs.borrow_mut();
        if exprs.len() <= e.index() {
            exprs.resize_with(e.index() + 1, || None);
        }
        exprs[e.index()].get_or_insert_default().clone()
    }

    /// `None` of a claim that the tree asks.
    fn claim(&self, it: &Interp<'_>, c: ClaimId) -> Option<Rc<Code>> {
        let make = || {
            let mut maker = Maker::new(it);
            maker.bind(it.itself);
            let body = maker.apart(|m| m.get(&it.prog.claim(c).expr));
            maker.code(Vec::new(), body, None).map(Rc::new)
        };
        self.claims[c.index()].get_or_init(make).clone()
    }
}

/// `None` for a body that is no expression, and where a `@post` asks for what was there before.
fn code_of(it: &Interp<'_>, f: FnId) -> Option<Code> {
    let d = it.prog.func(f);
    let Body::Define(e) = &d.body else { return None };
    let mut asks_before = false;
    let mut look = |x: &Expr| asks_before |= matches!(x.kind, ExprKind::Old(_));
    d.post.iter().for_each(|c| walk_expr(it.prog, &c.cond, &mut look));
    if asks_before {
        return None;
    }
    let mut maker = Maker::new(it);
    let mut args = Vec::new();
    for p in &d.params {
        let slot = maker.bind(p.name);
        args.extend(maker.check(&p.ty, it.labels.at(p.span)).map(|check| (slot, check)));
    }
    let pre = conditions(&mut maker, &d.pre);
    let scope = maker.scope();
    let body = maker.apart(|m| m.get(e));
    maker.leave(scope);
    let result = d.result.as_ref().and_then(|ty| maker.check(ty, it.labels.at(d.info.name_span)));
    let gave = maker.bind(Name::new("result"));
    let post = (gave, conditions(&mut maker, &d.post));
    Some(Code { pre, post, ..maker.code(args, body, result)? })
}

/// What one of them binds is gone with it.
fn conditions<'p>(maker: &mut Maker<'p>, all: &'p [Contract]) -> Vec<Branch<bool>> {
    let one = |c: &'p Contract| {
        let scope = maker.scope();
        let holds = maker.apart(|m| m.get(&c.cond));
        maker.leave(scope);
        holds
    };
    all.iter().map(one).collect()
}

/// `None` for an expression that does more than look, and for one that binds a local for whoever stands behind it or
/// writes one of those around it: what it is given are copies.
fn often(it: &Interp<'_>, codes: &Codes, env: &Env, e: &Expr) -> Option<Often> {
    let is_around = |root: &PlaceRoot| matches!(root, PlaceRoot::Local { name, .. } if env.get(*name).is_some());
    if !is_quiet(it.prog, it.typed, &codes.lookers, e) || binds(it.prog, e) || writes(it.prog, e, is_around) {
        return None;
    }
    let mut maker = Maker::new(it);
    let mut reads = Vec::new();
    walk_expr(it.prog, e, &mut |x| {
        if let ExprKind::Local(name) = x.kind
            && env.get(name).is_some()
            && !reads.contains(&name)
        {
            reads.push(name);
        }
    });
    for name in &reads {
        maker.bind(*name);
    }
    let body = maker.apart(|m| m.get(e));
    Some(Often { code: maker.code(Vec::new(), body, None)?, reads })
}

impl Interp<'_> {
    /// The call of `f` whose arguments are all that `env` has, by closures. `Err` gives them back: then nothing has run,
    /// and it is the tree's.
    pub(crate) fn enter(&mut self, f: FnId, env: Env) -> Result<Halted<Value>, Env> {
        // A task sees the states otherwise.
        let is_open = self.trees == 0 && !matches!(self.machine.frame, Frame::Task(_));
        let Some(codes) = self.codes.clone().filter(|_| is_open) else { return Err(env) };
        let Some(code) = codes.of(self, f) else { return Err(env) };
        let before = Before::of(self);
        let at = self.slots.len();
        let mut room = env.into_vars();
        self.slots.extend(room.drain(..).map(|(_, v)| v));
        let gave = self.within(&code, at, 0);
        if let Err(Stop::Trouble) = gave {
            before.again(self);
            codes.fns[f.index()].has_trouble();
            room.extend(self.prog.func(f).params.iter().map(|p| p.name).zip(self.slots.drain(at..)));
            // What the tree says of this call it says of all that the call makes.
            self.trees += 1;
            let gave = self.call_anew(f, Env::for_call(Vec::new(), room));
            self.trees -= 1;
            return Ok(gave);
        }
        self.slots.truncate(at);
        self.rooms.push(room);
        Ok(gave.map_err(|stop| match stop {
            Stop::Fail(f) => Halt::Fail(f),
            Stop::Trouble => Halt::Unknown,
        }))
    }

    /// The value of `e`, which is evaluated again and again: by closures, if that pays and nobody can tell.
    pub(crate) fn eval_often(&mut self, env: &mut Env, e: &Expr) -> Halted<Value> {
        if let Some(v) = self.glance(env, e) {
            return Ok(v.into_owned());
        }
        if let Some(gave) = self.codes.clone().and_then(|codes| self.by_codes(&codes, env, e)) {
            return gave;
        }
        self.eval(env, e)
    }

    /// `None`: nothing has run.
    fn by_codes(&mut self, codes: &Codes, env: &Env, e: &Expr) -> Option<Halted<Value>> {
        let is_told = self.watch.as_ref().is_some_and(|w| w.is_told_all() || w.is_told_calls());
        let is_plain = env.targs().is_empty() && !matches!(self.machine.frame, Frame::Task(_));
        if self.trees > 0 || is_told || !is_plain || self.constants.is_making() || e.id == ExprId::NONE {
            return None;
        }
        let known = codes.expr(e.id);
        let often = known.get(codes.often, || often(self, codes, env, e))?;
        let before = Before::of(self);
        let at = self.slots.len();
        for name in &often.reads {
            let Some(v) = env.get(*name).cloned() else {
                self.slots.truncate(at);
                return None;
            };
            self.slots.push(v);
        }
        let gave = self.within(&often.code, at, 0);
        self.slots.truncate(at);
        match gave {
            Ok(v) => Some(Ok(v)),
            Err(Stop::Fail(f)) => Some(Err(Halt::Fail(f))),
            Err(Stop::Trouble) => {
                before.again(self);
                known.has_trouble();
                None
            }
        }
    }

    /// Runs `code`, whose arguments stand from `at` on, `level` evaluations inside the code that runs. They stay there.
    fn within(&mut self, code: &Code, at: usize, level: u32) -> Ran<Value> {
        let depth = self.depth_left;
        let left = depth.checked_sub(level).filter(|left| *left >= code.need).ok_or(Stop::Trouble)?;
        let base = std::mem::replace(&mut self.base, at);
        self.depth_left = left;
        self.slots.resize(at + code.size, Value::Unit);
        let gave = code.run(self);
        self.base = base;
        self.depth_left = depth;
        gave
    }

    /// A call of `f` from inside of closures. Its arguments stand from `at` on, and are gone when it ends.
    fn call_code(&mut self, f: FnId, at: usize, level: u32) -> Ran<Value> {
        let code = self.codes.clone().and_then(|codes| codes.of(self, f));
        if let Some(code) = code {
            let gave = self.within(&code, at, level);
            // Of trouble the outermost call speaks, and takes its arguments from where they stand.
            if !matches!(gave, Err(Stop::Trouble)) {
                self.slots.truncate(at);
            }
            return gave;
        }
        let mut room = self.rooms.pop().unwrap_or_default();
        room.extend(self.prog.func(f).params.iter().map(|p| p.name).zip(self.slots.drain(at..)));
        self.aloud(level, |it| it.call_bound(f, Env::for_call(Vec::new(), room)))
    }

    /// `run`, which is the tree's, `level` evaluations inside the code that runs.
    fn aloud<T>(&mut self, level: u32, run: impl FnOnce(&mut Self) -> Halted<T>) -> Ran<T> {
        let depth = self.depth_left;
        self.depth_left = depth.checked_sub(level).ok_or(Stop::Trouble)?;
        let gave = run(self);
        self.depth_left = depth;
        ran(gave)
    }

    fn charge(&self, steps: u64) -> Ran<()> {
        if self.fuel.spend(steps) { Ok(()) } else { Err(Stop::Trouble) }
    }

    fn local(&self, slot: usize) -> &Value {
        &self.slots[self.base + slot]
    }

    fn set(&mut self, slot: usize, v: Value) {
        let at = self.base + slot;
        self.slots[at] = v;
    }

    fn whole(&self, slot: usize) -> Ran<i128> {
        if let Value::Int(n) = self.local(slot) { Ok(*n) } else { Err(Stop::Trouble) }
    }
}

/// What a call by closures changes, as it was before.
struct Before {
    steps: u64,
    constants: Read,
}

impl Before {
    fn of(it: &Interp<'_>) -> Before {
        Before { steps: it.steps_left(), constants: it.read_so_far() }
    }

    fn again(&self, it: &mut Interp<'_>) {
        it.fuel.left.set(self.steps);
        it.unread(&self.constants);
    }
}
