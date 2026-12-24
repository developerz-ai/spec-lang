//! What makes closures of a body: its locals by place, the steps it owes, the depth it needs.

use super::check::Check;
use super::number::Num;
use super::{Code, Op, Ran, Stop};
use crate::interp::Interp;
use crate::value::Value;
use spec_lang_ir::{Expr, ExprId, LabelSet, Name, Program, Shapes, Ty};
use spec_lang_types::{Labels, Type, Typed};
use std::rc::Rc;

/// The closures of an expression, by the kind of its value.
pub(super) enum Made {
    Int(Num),
    Bool(Op<bool>),
    Value(Op<Value>),
}

/// What closures can give. A value of another kind than its expression has is trouble.
pub(super) trait Held: Sized {
    fn of(v: Value) -> Ran<Self>;
    fn op(made: Made) -> Op<Self>;
    fn made(op: Op<Self>) -> Made;
}

impl Held for i128 {
    fn of(v: Value) -> Ran<i128> {
        if let Value::Int(n) = v { Ok(n) } else { Err(Stop::Trouble) }
    }

    fn op(made: Made) -> Op<i128> {
        match made {
            Made::Int(n) => n.op(),
            Made::Bool(_) => Box::new(|_| Err(Stop::Trouble)),
            Made::Value(v) => Box::new(move |it| i128::of(v(it)?)),
        }
    }

    fn made(op: Op<i128>) -> Made {
        Made::Int(Num::Op(op))
    }
}

impl Held for bool {
    fn of(v: Value) -> Ran<bool> {
        if let Value::Bool(b) = v { Ok(b) } else { Err(Stop::Trouble) }
    }

    fn op(made: Made) -> Op<bool> {
        match made {
            Made::Bool(b) => b,
            Made::Int(_) => Box::new(|_| Err(Stop::Trouble)),
            Made::Value(v) => Box::new(move |it| bool::of(v(it)?)),
        }
    }

    fn made(op: Op<bool>) -> Made {
        Made::Bool(op)
    }
}

impl Held for Value {
    fn of(v: Value) -> Ran<Value> {
        Ok(v)
    }

    fn op(made: Made) -> Op<Value> {
        match made {
            Made::Value(v) => v,
            Made::Int(Num::Slot(slot)) => Box::new(move |it| Ok(it.local(slot).clone())),
            Made::Int(n) => {
                let n = n.op();
                Box::new(move |it| Ok(Value::Int(n(it)?)))
            }
            Made::Bool(b) => Box::new(move |it| Ok(Value::Bool(b(it)?))),
        }
    }

    fn made(op: Op<Value>) -> Made {
        Made::Value(op)
    }
}

/// What runs only sometimes, or more than once, with the steps of one time.
pub(super) struct Branch<T> {
    /// Spent before it runs: all of its steps, where it cannot fail on the way.
    pub(super) start: u64,
    op: Op<T>,
    end: u64,
}

impl<T> Branch<T> {
    pub(super) fn run(&self, it: &mut Interp<'_>) -> Ran<T> {
        it.charge(self.start)?;
        let gave = (self.op)(it)?;
        it.charge(self.end)?;
        Ok(gave)
    }
}

/// Where the locals stood before a part of a body.
pub(super) struct Scope {
    names: usize,
    next: usize,
}

/// Makes the closures of one body.
///
/// The tree spends a step where it comes to an expression or a statement, before anything inside. The closures spend
/// them later and more at a time: those that are owed are counted while the body is gone through in the order in which it
/// runs, and spent before whatever can fail ([`Maker::owes_all`]) and where the way parts. So a failure finds spent what
/// the tree has spent, and so does the end of the body. In between nobody can look, and where there are too few of them
/// there is trouble.
pub(super) struct Maker<'p> {
    pub(super) prog: &'p Program,
    pub(super) typed: &'p Typed,
    pub(super) labels: &'p Labels,
    pub(super) shapes: Rc<Shapes>,
    /// What a variant without fields holds.
    pub(super) nothing: Rc<[Value]>,
    names: Vec<(Name, usize)>,
    /// The first place that no local has now, and how many there have to be.
    next: usize,
    size: usize,
    /// How many evaluations are around the one that is looked at, and the most of them at once.
    pub(super) level: u32,
    need: u32,
    owed: u64,
    /// How many of the closures so far can fail.
    fails: u32,
    /// The last expression that is left to the tree.
    pub(super) tree: ExprId,
}

impl<'p> Maker<'p> {
    pub(super) fn new(it: &Interp<'p>) -> Maker<'p> {
        Maker {
            prog: it.prog,
            typed: it.typed,
            labels: it.labels,
            shapes: it.shapes.clone(),
            nothing: it.nothing.clone(),
            names: Vec::new(),
            next: 0,
            size: 0,
            level: 0,
            need: 0,
            owed: 0,
            fails: 0,
            tree: ExprId::NONE,
        }
    }

    pub(super) fn code(self, args: Vec<(usize, Check)>, body: Branch<Value>, result: Option<Check>) -> Code {
        Code { args, pre: Vec::new(), body, result, post: (0, Vec::new()), size: self.size, need: self.need }
    }

    /// A place for a local that is bound here.
    pub(super) fn bind(&mut self, name: Name) -> usize {
        let slot = self.hidden();
        self.names.push((name, slot));
        slot
    }

    /// A place that no name leads to, for as long as the scope lasts.
    pub(super) fn hidden(&mut self) -> usize {
        self.next += 1;
        self.size = self.size.max(self.next);
        self.next - 1
    }

    pub(super) fn place(&self, name: Name) -> Option<usize> {
        self.names.iter().rev().find(|(n, _)| *n == name).map(|(_, slot)| *slot)
    }

    /// The locals as the tree has them: names and places, in the order they were bound.
    pub(super) fn locals(&self) -> Rc<[(Name, usize)]> {
        self.names.as_slice().into()
    }

    pub(super) fn scope(&self) -> Scope {
        Scope { names: self.names.len(), next: self.next }
    }

    /// How it stands, for [`Self::back`]: before something that may turn out to be left to the tree.
    pub(super) fn now(&self) -> (Scope, u32, u64, u32) {
        (self.scope(), self.level, self.owed, self.fails)
    }

    pub(super) fn back(&mut self, (scope, level, owed, fails): (Scope, u32, u64, u32)) {
        self.leave(scope);
        (self.level, self.owed, self.fails) = (level, owed, fails);
    }

    pub(super) fn fails(&self) -> u32 {
        self.fails
    }

    pub(super) fn leave(&mut self, scope: Scope) {
        self.names.truncate(scope.names);
        self.next = scope.next;
    }

    /// `make`, one evaluation further inside.
    pub(super) fn deeper<T>(&mut self, make: impl FnOnce(&mut Self) -> T) -> T {
        self.level += 1;
        self.needs(0);
        let made = make(self);
        self.level -= 1;
        made
    }

    /// So many evaluations more may nest here.
    pub(super) fn needs(&mut self, more: u32) {
        self.need = self.need.max(self.level + more);
    }

    pub(super) fn owes(&mut self, steps: u64) {
        self.owed += steps;
    }

    /// The steps to spend before something that can fail.
    pub(super) fn owes_all(&mut self) -> u64 {
        self.fails += 1;
        std::mem::take(&mut self.owed)
    }

    /// The steps to spend where the way parts.
    pub(super) fn so_far(&mut self) -> u64 {
        std::mem::take(&mut self.owed)
    }

    /// `make`, whose steps are spent only when it runs.
    pub(super) fn apart<T>(&mut self, make: impl FnOnce(&mut Self) -> Op<T>) -> Branch<T> {
        let (owed, fails) = (std::mem::take(&mut self.owed), self.fails);
        let op = make(self);
        let left = std::mem::replace(&mut self.owed, owed);
        let (start, end) = if self.fails == fails { (left, 0) } else { (0, left) };
        Branch { start, op, end }
    }

    /// The closures of `e`, for whoever takes a `T`.
    pub(super) fn get<T: Held>(&mut self, e: &'p Expr) -> Op<T> {
        T::op(self.expr(e))
    }

    pub(super) fn is_left_to_the_tree(&self, e: &Expr) -> bool {
        self.tree == e.id
    }

    pub(super) fn is_int(&self, e: &Expr) -> bool {
        matches!(self.typed.ty(e), Some(Type::Int(unit)) if unit.is_none())
    }

    pub(super) fn is_bool(&self, e: &Expr) -> bool {
        matches!(self.typed.ty(e), Some(Type::Bool))
    }

    /// What a value has to be asked here to be of the type `ty`; `None` where every one is.
    pub(super) fn check(&mut self, ty: &Ty, labels: LabelSet) -> Option<Check> {
        let (check, more) = Check::of(self, ty, labels);
        self.needs(more);
        check
    }
}
