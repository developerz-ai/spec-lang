//! Which items of the queue may go next, so that a turn does not go through all that wait (`README.md`, The runs at hand).
//! The queue is a list without numbers, for that is its form in a store; everything here follows from it.

use super::kernel::Queue;
use super::make::{At, Cases, Making, Named, Shape, named, place};
use crate::node::*;
use crate::program::Wait;
use crate::{LTy, Prim};
use spec_lang_ir::{FnId, RuleId, StateId, TypeId};

/// An item is known by the number of its arrival: one more than that of the item before it when it came.
#[derive(Debug)]
pub(super) struct Lanes {
    /// `List[number]`: of each item in the queue, in its order, so they ascend.
    arrivals: StateId,
    /// `Map[(commit, listener), List[number]]`: who waits in each lane, the first first. No lane is empty.
    lanes: StateId,
    /// `fn (item) -> Int`: its listener.
    listener: FnId,
    /// `fn (number) -> Int`: the place of an item in the queue.
    place_of: FnId,
    /// `rule (commit, listener)`: an item was put at the end of the queue.
    pub(super) came: RuleId,
}

fn numbers() -> LTy {
    LTy::list(LTy::Int)
}

fn lane() -> LTy {
    LTy::Tuple(vec![LTy::Int, LTy::Int])
}

fn all(state: StateId, ty: LTy) -> Place {
    place(PlaceRoot::State(state), Vec::new(), ty)
}

impl Lanes {
    pub(super) fn make(m: &mut Making<'_>, at: At, item: &Cases, waits: &[Wait]) -> Lanes {
        let arrivals = m.state(at, "arrivals", numbers(), None);
        let lanes = m.state(at, "lanes", LTy::map(lane(), numbers()), None);
        let of = named("item", item.ty());
        let arms = waits.iter().enumerate().map(|(tag, w)| at.arm(item, tag, |_| at.int(w.rule.0))).collect();
        let listener = m.func(at, "listener", std::slice::from_ref(&of), at.choose(at.local(&of), arms));
        let place_of = place_of(m, at, arrivals);
        let came = came(m, at, arrivals, lanes);
        Lanes { arrivals, lanes, listener, place_of, came }
    }

    pub(super) fn states(&self) -> [StateId; 2] {
        [self.arrivals, self.lanes]
    }

    pub(super) fn place_of(&self, at: At, number: Expr) -> Expr {
        at.call_fn(self.place_of, vec![number], LTy::Int)
    }

    /// Nobody waits.
    pub(super) fn empty(&self, at: At) -> [Stmt; 2] {
        let lanes = LTy::map(lane(), numbers());
        [
            at.assign(all(self.arrivals, numbers()), at.nothing(numbers())),
            at.assign(all(self.lanes, lanes.clone()), at.e(ExprKind::MapOf(Vec::new()), lanes)),
        ]
    }

    /// The first of each lane, in the order of the queue, as a local `List[Turn]`.
    pub(super) fn first(&self, at: At, turn: &Cases) -> (Named, Vec<Stmt>) {
        let of = |n: &Named| place(PlaceRoot::Local(n.0.clone()), Vec::new(), n.1.clone());
        let (heads, bind_heads) = at.var("heads", at.nothing(numbers()));
        let (first, bind_first) = at.var("first", at.nothing(LTy::list(turn.ty())));
        let waiting = named("waiting", numbers());
        let lanes = at.state(self.lanes, &LTy::map(lane(), numbers()));
        let lanes = at.prim(Prim::MapValues, vec![lanes], LTy::list(numbers()));
        let head = at.prim(Prim::ListIndex, vec![at.local(&waiting), at.int(0)], LTy::Int);
        let number = named("number", LTy::Int);
        let sorted = at.prim(Prim::ListSort, vec![at.local(&heads), at.bool(false)], numbers());
        let asked = at.variant(turn, 0, vec![at.local(&number)]);
        let stmts = vec![
            bind_heads,
            at.for_(&waiting, lanes, vec![at.mutate(of(&heads), Prim::ListPush, vec![head])]),
            bind_first,
            at.for_(&number, sorted, vec![at.mutate(of(&first), Prim::ListPush, vec![asked])]),
        ];
        (first, stmts)
    }

    /// The commit and the listener of an item that waits.
    fn lane_of(&self, at: At, queued: &Shape, item: &Named) -> Vec<Expr> {
        let listener = at.call_fn(self.listener, vec![at.field(queued, at.local(item), "item")], LTy::Int);
        vec![at.field(queued, at.local(item), "commit"), listener]
    }

    pub(super) fn comes(&self, at: At, lane: Vec<Expr>) -> Stmt {
        at.s(StmtKind::Expr(at.call_rule(self.came, lane, LTy::Unit)))
    }

    /// `item`, the first of its lane, went from the place `from` in the queue.
    pub(super) fn went(&self, at: At, option: TypeId, queued: &Shape, item: &Named, from: &Named) -> Vec<Stmt> {
        let lanes = LTy::map(lane(), numbers());
        let (own, bind) = at.let_("own", at.e(ExprKind::Tuple(self.lane_of(at, queued, item)), lane()));
        let to = of_lane(at, self.lanes, &own);
        // Asked in an `Option`: an expression that is the list itself pays for all who wait.
        let known = vec![at.state(self.lanes, &lanes), at.local(&own)];
        let known = at.prim(Prim::MapGet, known, LTy::option(numbers()));
        let size = at.prim(Prim::ListSize, vec![at.local(&named("waiting", numbers()))], LTy::Int);
        let is_last = at.if_some(option, known, "waiting", at.eq(size, at.int(1)), at.bool(true));
        let next = StmtKind::If {
            cond: is_last,
            then: at.block(vec![at.mutate(all(self.lanes, lanes), Prim::MapRemove, vec![at.local(&own)])]),
            els: Some(at.block(vec![at.mutate(to, Prim::ListRemove, vec![at.int(0)])])),
        };
        vec![bind, at.mutate(all(self.arrivals, numbers()), Prim::ListRemove, vec![at.local(from)]), at.s(next)]
    }
}

impl Queue {
    /// Makes `arrivals` and `lanes` again, from the queue alone.
    pub(super) fn lanes_again(&self, at: At) -> Vec<Stmt> {
        let Some(lanes) = &self.lanes else { return Vec::new() };
        let queued = named("queued", self.queued.ty());
        let came = lanes.comes(at, lanes.lane_of(at, &self.queued, &queued));
        lanes.empty(at).into_iter().chain([at.for_(&queued, self.waiting(at), vec![came])]).collect()
    }
}

fn of_lane(at: At, lanes: StateId, own: &Named) -> Place {
    place(PlaceRoot::State(lanes), vec![PlaceStep::MapKey(at.local(own))], numbers())
}

/// Halving, for the numbers ascend.
fn place_of(m: &mut Making<'_>, at: At, arrivals: StateId) -> FnId {
    let number = named("number", LTy::Int);
    let to = |n: &Named| place(PlaceRoot::Local(n.0.clone()), Vec::new(), LTy::Int);
    let less = |a, b| at.prim(Prim::IntLt, vec![a, b], LTy::Bool);
    let arrived = || at.state(arrivals, &numbers());
    let (low, bind_low) = at.var("low", at.int(0));
    let (high, bind_high) = at.var("high", at.prim(Prim::ListSize, vec![arrived()], LTy::Int));
    let both = at.prim(Prim::IntAdd, vec![at.local(&low), at.local(&high)], LTy::Int);
    let (middle, bind_middle) =
        at.let_("middle", at.prim(Prim::IntWrapShr, vec![both, at.int(1), at.int(64)], LTy::Int));
    let there = at.prim(Prim::ListIndex, vec![arrived(), at.local(&middle)], LTy::Int);
    let halve = StmtKind::If {
        cond: less(there, at.local(&number)),
        then: at.block(vec![at.assign(to(&low), at.add(at.local(&middle), 1))]),
        els: Some(at.block(vec![at.assign(to(&high), at.local(&middle))])),
    };
    let body = at.block(vec![bind_middle, at.s(halve)]);
    let halve = at.s(StmtKind::While { cond: less(at.local(&low), at.local(&high)), body });
    let body = at.value(vec![bind_low, bind_high, halve, at.ret(at.local(&low))], LTy::Int);
    m.func(at, "place_of", &[number], body)
}

fn came(m: &mut Making<'_>, at: At, arrivals: StateId, lanes: StateId) -> RuleId {
    let params = [named("commit", LTy::Int), named("listener", LTy::Int)];
    let arrived = || at.state(arrivals, &numbers());
    let last = at.prim(Prim::ListLast, vec![arrived()], LTy::Int);
    let is_first = at.eq(at.prim(Prim::ListSize, vec![arrived()], LTy::Int), at.int(0));
    let (number, bind_number) = at.let_("number", at.if_else(is_first, at.int(0), at.add(last, 1)));
    let (own, bind_own) = at.let_("own", at.e(ExprKind::Tuple(at.locals(&params)), lane()));
    let known = vec![at.state(lanes, &LTy::map(lane(), numbers())), at.local(&own)];
    let alone = at.e(ExprKind::List(vec![at.local(&number)]), numbers());
    let behind = StmtKind::If {
        cond: at.prim(Prim::MapHas, known, LTy::Bool),
        then: at.block(vec![at.mutate(of_lane(at, lanes, &own), Prim::ListPush, vec![at.local(&number)])]),
        els: Some(at.block(vec![at.assign(of_lane(at, lanes, &own), alone)])),
    };
    let arrives = at.mutate(all(arrivals, numbers()), Prim::ListPush, vec![at.local(&number)]);
    m.rule(at, "came", &params, at.value(vec![bind_number, arrives, bind_own, at.s(behind)], LTy::Unit))
}
