//! What of a table of runs is at hand, so that a turn costs the same however many runs came before it (`README.md`, The
//! runs at hand). Everything here follows from the tables: no store has it, and `Kernel.index` makes it again.

use super::make::{At, Cases, Making, Named, named, place};
use super::runs::{LIVE, Runs, Shared};
use crate::node::*;
use crate::program::{Body, Index};
use crate::{LTy, Prim};
use spec_lang_ir::{RuleId, StateId};

/// `Map[number, Turn]`: the runs of every task that may go on now, each as the turn that it is. No two runs have one number,
/// so its values are in the order in which `ready` gives them.
pub(super) struct Awake {
    state: StateId,
    turn: Cases,
}

impl Awake {
    /// `turn`: variant 0 is an item of the queue, variant `i + 1` a run of the `i`-th task.
    pub(super) fn make(m: &mut Making<'_>, at: At, turn: Cases) -> Awake {
        let state = m.state(at, "awake", LTy::map(LTy::Int, turn.ty()), None);
        Awake { state, turn }
    }

    fn ty(&self) -> LTy {
        LTy::map(LTy::Int, self.turn.ty())
    }

    /// The turns, by the numbers of the runs.
    pub(super) fn turns(&self, at: At) -> Expr {
        at.prim(Prim::MapValues, vec![at.state(self.state, &self.ty())], LTy::list(self.turn.ty()))
    }

    fn all(&self) -> Place {
        place(PlaceRoot::State(self.state), Vec::new(), self.ty())
    }

    /// No run may go on.
    pub(super) fn empty(&self, at: At) -> Stmt {
        at.assign(self.all(), at.e(ExprKind::MapOf(Vec::new()), self.ty()))
    }

    fn put(&self, at: At, number: Expr, turn: Expr) -> Stmt {
        let to = place(PlaceRoot::State(self.state), vec![PlaceStep::MapKey(number)], self.turn.ty());
        at.assign(to, turn)
    }

    fn remove(&self, at: At, number: Expr) -> Stmt {
        at.mutate(self.all(), Prim::MapRemove, vec![number])
    }
}

/// The other indices of one table; `None` where another, or the table itself, says the same.
#[derive(Debug, Default)]
pub(super) struct Indices {
    /// `Map[number, key]`: the runs that have not ended. Of a task with keys of its own: any other table has no more.
    pub(super) live: Option<StateId>,
    /// `Map[number, key]`: those that sleep until some time.
    asleep: Option<StateId>,
    /// `Map[Waited, Set[key]]`: by the run that is waited for, those whose journal has a call wait for it.
    callers: Option<(StateId, LTy)>,
    /// `rule (key)`: the run of this key was written or is gone, so it moves to where it belongs.
    pub(super) indexed: Option<RuleId>,
    /// `rule (key)`: the journal of this run is about to be emptied.
    pub(super) dropped: Option<RuleId>,
}

impl Indices {
    fn states(&self) -> impl Iterator<Item = StateId> {
        let callers = self.callers.as_ref().map(|(s, _)| *s);
        [self.live, self.asleep, callers].into_iter().flatten()
    }
}

impl Runs {
    /// Makes what this table needs, before any rule writes to it.
    pub(super) fn make_index(&mut self, m: &mut Making<'_>, at: At, shared: &Shared<'_>) {
        let by_number = LTy::map(LTy::Int, self.key.clone());
        let waits = !self.awaits.is_empty();
        let mut state = |name: &str, ty: &LTy| Some(m.state(at, &format!("{}_{name}", self.name), ty.clone(), None));
        if self.keyed {
            self.index.live = state("live", &by_number);
        }
        if self.sleeps {
            self.index.asleep = state("asleep", &by_number);
        }
        if let Some(waited) = shared.waited.as_ref().filter(|_| waits) {
            let ty = LTy::map(waited.ty(), LTy::set(self.key.clone()));
            self.index.callers = state("callers", &ty).map(|s| (s, ty));
        }
        self.index.indexed = shared.awake.map(|awake| self.indexed_rule(m, at, awake));
        if self.index.callers.is_some() {
            self.index.dropped = Some(self.dropped_rule(m, at, shared));
        }
    }

    fn by_number(&self) -> LTy {
        LTy::map(LTy::Int, self.key.clone())
    }

    fn indexed_rule(&self, m: &mut Making<'_>, at: At, awake: &Awake) -> RuleId {
        let key = self.key_param();
        let run = named("run", self.run.ty());
        let field = |name| at.field(&self.run, at.local(&run), name);
        let sleeps = at.if_some(m.lir.option_type, field("sleeps"), "until", at.bool(true), at.bool(false));
        let belongs = [(self.index.live, self.is(at, field("end"), LIVE)), (self.index.asleep, sleeps)];
        let to = |s: StateId| place(PlaceRoot::State(s), Vec::new(), self.by_number());
        let remove = |s: StateId, number: Expr| at.mutate(to(s), Prim::MapRemove, vec![number]);
        let either =
            |cond, then, els| at.s(StmtKind::If { cond, then: at.block(vec![then]), els: Some(at.block(vec![els])) });
        let turn = at.variant(&awake.turn, self.tag, vec![field("number"), at.local(&key)]);
        let mut there = vec![either(
            self.awake(m.lir, at, &run),
            awake.put(at, field("number"), turn),
            awake.remove(at, field("number")),
        )];
        for (state, belongs) in belongs {
            let Some(s) = state else { continue };
            let entry = place(PlaceRoot::State(s), vec![PlaceStep::MapKey(field("number"))], self.key.clone());
            there.push(either(belongs, at.assign(entry, at.local(&key)), remove(s, field("number"))));
        }
        // Only a run without a key of the program goes from its table, and that one's key is its number.
        let mut gone = Vec::new();
        if !self.keyed {
            gone.push(awake.remove(at, at.local(&key)));
            gone.extend(self.index.asleep.map(|s| remove(s, at.local(&key))));
        }
        let known = at.prim(Prim::MapGet, vec![self.all(at), at.local(&key)], LTy::option(self.run.ty()));
        let body = at.if_some(m.lir.option_type, known, "run", at.value(there, LTy::Unit), at.value(gone, LTy::Unit));
        m.rule(at, &format!("{}_indexed", self.name), &[key], body)
    }

    fn dropped_rule(&self, m: &mut Making<'_>, at: At, shared: &Shared<'_>) -> RuleId {
        let key = self.key_param();
        let (run, bind) = at.let_("run", self.one(at, &key));
        let each = self.each_wait(at, shared, &run, |on| {
            let (Some(all), Some((read, to))) = (self.callers(at), self.callers_of(at, &on)) else { return Vec::new() };
            let size = at.prim(Prim::SetSize, vec![read], LTy::Int);
            let last = at.mutate(all.1, Prim::MapRemove, vec![on.clone()]);
            // Two calls of one journal can wait for the same run.
            let has = at.prim(Prim::MapHas, vec![all.0, on], LTy::Bool);
            let remove = at.mutate(to, Prim::SetRemove, vec![at.local(&key)]);
            vec![at.when(has, vec![remove, at.when(at.eq(size, at.int(0)), vec![last])])]
        });
        m.rule(at, &format!("{}_dropped", self.name), &[key], at.value(vec![bind, each], LTy::Unit))
    }

    /// `callers`, to be read and to be written.
    fn callers(&self, at: At) -> Option<(Expr, Place)> {
        let (state, ty) = self.index.callers.as_ref()?;
        Some((at.state(*state, ty), place(PlaceRoot::State(*state), Vec::new(), ty.clone())))
    }

    /// What it has for the run `on`.
    fn callers_of(&self, at: At, on: &Expr) -> Option<(Expr, Place)> {
        let ty = LTy::set(self.key.clone());
        let (all, Place { root, .. }) = self.callers(at)?;
        let to = place(root, vec![PlaceStep::MapKey(on.clone())], ty.clone());
        Some((at.prim(Prim::MapIndex, vec![all, on.clone()], ty), to))
    }

    /// `what` for each run that the journal of `run` has a call wait for.
    fn each_wait(&self, at: At, shared: &Shared<'_>, run: &Named, what: impl FnOnce(Expr) -> Vec<Stmt>) -> Stmt {
        let journal = || at.field(&self.run, at.local(run), "journal");
        let path = named("path", LTy::list(LTy::Int));
        let paths = at.prim(Prim::MapKeys, vec![journal()], LTy::list(path.1.clone()));
        let noted = at.prim(Prim::MapIndex, vec![journal(), at.local(&path)], shared.entry.ty());
        at.for_(&path, paths, vec![self.if_waits(at, shared, noted, what)])
    }

    /// `what` where `entry` says that a call waits for a run.
    fn if_waits(&self, at: At, shared: &Shared<'_>, entry: Expr, what: impl FnOnce(Expr) -> Vec<Stmt>) -> Stmt {
        let waits =
            at.arm(&shared.entry, shared.waits, |mut of| at.value(of.pop().map(what).unwrap_or_default(), LTy::Unit));
        let other = Arm { pat: Pat::default(), value: at.unit() };
        at.s(StmtKind::Expr(at.choose(entry, vec![waits, other])))
    }

    /// The journal of the run `key` has the entry `entry` from now on.
    pub(super) fn waits_noted(&self, at: At, shared: &Shared<'_>, key: &Named, entry: Expr) -> Option<Stmt> {
        self.index.callers.as_ref()?;
        Some(self.if_waits(at, shared, entry, |on| self.called_by(at, on, at.local(key))))
    }

    fn called_by(&self, at: At, on: Expr, key: Expr) -> Vec<Stmt> {
        let (Some((all, _)), Some((_, to))) = (self.callers(at), self.callers_of(at, &on)) else { return Vec::new() };
        let none = at.e(ExprKind::SetOf(Vec::new()), LTy::set(self.key.clone()));
        let is_first = at.not(at.prim(Prim::MapHas, vec![all, on], LTy::Bool));
        vec![at.when(is_first, vec![at.assign(to.clone(), none)]), at.mutate(to, Prim::SetInsert, vec![key])]
    }

    /// `what` for the key of each run whose journal has a call wait for `on`, and then nobody waits for it.
    pub(super) fn each_caller(&self, at: At, on: &Named, what: impl FnOnce(&Named) -> Vec<Stmt>) -> Option<Stmt> {
        let ((read, to), (those, _)) = (self.callers(at)?, self.callers_of(at, &at.local(on))?);
        let has = at.prim(Prim::MapHas, vec![read, at.local(on)], LTy::Bool);
        let key = named("caller", self.key.clone());
        let gone = at.mutate(to, Prim::MapRemove, vec![at.local(on)]);
        let those = at.prim(Prim::SetList, vec![those], LTy::list(self.key.clone()));
        Some(at.when(has, vec![at.for_(&key, those, what(&key)), gone]))
    }

    /// The call of `indexed` after a write to the run of `key`.
    pub(super) fn moves(&self, at: At, key: &Named) -> Option<Stmt> {
        let call = at.call_rule(self.index.indexed?, vec![at.local(key)], LTy::Unit);
        Some(at.s(StmtKind::Expr(call)))
    }

    /// The call of `dropped` before its journal is emptied.
    pub(super) fn drops(&self, at: At, key: &Named) -> Option<Stmt> {
        let call = at.call_rule(self.index.dropped?, vec![at.local(key)], LTy::Unit);
        Some(at.s(StmtKind::Expr(call)))
    }

    /// `for` over what an index has, by number: `what` is given the number and the key.
    fn each_of(&self, at: At, index: StateId, what: impl FnOnce(&Named, &Named) -> Vec<Stmt>) -> Stmt {
        let all = || at.state(index, &self.by_number());
        let number = named("number", LTy::Int);
        let numbers = at.prim(Prim::MapKeys, vec![all()], LTy::list(LTy::Int));
        let (key, bind) = at.let_("run_key", at.prim(Prim::MapIndex, vec![all(), at.local(&number)], self.key.clone()));
        let body = what(&number, &key);
        at.for_(&number, numbers, std::iter::once(bind).chain(body).collect())
    }

    /// `body` for each run that sleeps.
    pub(super) fn each_asleep(&self, at: At, body: impl FnOnce(&Named) -> Vec<Stmt>) -> Option<Stmt> {
        Some(self.each_of(at, self.index.asleep?, |_, key| {
            let (run, bind) = at.let_("run", self.one(at, key));
            std::iter::once(bind).chain(body(&run)).collect()
        }))
    }

    /// The runs that live are gone.
    pub(super) fn forget(&self, at: At) -> Vec<Stmt> {
        let ty = LTy::map(self.key.clone(), self.run.ty());
        let all = place(PlaceRoot::State(self.table), Vec::new(), ty.clone());
        let table = match self.index.live {
            Some(live) => self.each_of(at, live, |_, key| vec![at.mutate(all, Prim::MapRemove, vec![at.local(key)])]),
            None => at.assign(all, at.e(ExprKind::MapOf(Vec::new()), ty)),
        };
        std::iter::once(table).chain(self.empty(at)).collect()
    }

    /// Every index has nothing.
    fn empty(&self, at: At) -> Vec<Stmt> {
        let numbers = [self.index.live, self.index.asleep].into_iter().flatten();
        let numbers = numbers.map(|s| place(PlaceRoot::State(s), Vec::new(), self.by_number()));
        let none = |to: Place| {
            let ty = to.ty.clone();
            at.assign(to, at.e(ExprKind::MapOf(Vec::new()), ty))
        };
        numbers.chain(self.callers(at).map(|(_, to)| to)).map(none).collect()
    }

    /// How many live.
    pub(super) fn living(&self, at: At) -> Expr {
        let all = self.index.live.map_or_else(|| self.all(at), |live| at.state(live, &self.by_number()));
        at.prim(Prim::MapSize, vec![all], LTy::Int)
    }
}

/// The rule that makes again what a store does not say does `more`, too.
pub(super) fn also(m: &mut Making<'_>, at: At, index: Option<Index>, more: Stmt) -> Index {
    let Some(index) = index else {
        return Index {
            again: m.rule(at, "index", &[], at.value(vec![more], LTy::Unit)),
            states: Vec::new(),
            came: None,
        };
    };
    let again = &mut m.lir.rules[index.again.index()].body;
    let own = std::mem::replace(again, Body::Expr(at.unit()));
    let own = own.expr().cloned().map(|e| at.s(StmtKind::Expr(e)));
    *again = Body::Expr(at.value(own.into_iter().chain([more]).collect(), LTy::Unit));
    index
}

/// `rule ()`: every index is made again, from the tables alone.
pub(super) fn index(m: &mut Making<'_>, at: At, shared: &Shared<'_>, runs: &[Runs]) -> Option<Index> {
    let lanes = shared.queue.lanes.as_ref();
    if runs.is_empty() && lanes.is_none() {
        return None;
    }
    let of_queue = lanes.into_iter().flat_map(|l| l.states());
    let of_runs = runs.iter().flat_map(|r| r.index.states());
    let states = of_queue.chain(shared.awake.map(|a| a.state)).chain(of_runs).collect();
    let mut stmts = shared.queue.lanes_again(at);
    stmts.extend(shared.awake.map(|a| a.empty(at)));
    for r in runs {
        stmts.extend(r.empty(at));
        let Some(indexed) = r.index.indexed else { continue };
        stmts.push(r.each(at, |run, r| {
            let key = || at.field(&r.run, at.local(run), "key");
            let moves = at.call_rule(indexed, vec![key()], LTy::Unit);
            let calls = r.index.callers.is_some();
            let calls = calls.then(|| r.each_wait(at, shared, run, |on| r.called_by(at, on, key())));
            std::iter::once(at.s(StmtKind::Expr(moves))).chain(calls).collect()
        }));
    }
    let came = lanes.map(|l| l.came);
    Some(Index { again: m.rule(at, "index", &[], at.value(stmts, LTy::Unit)), states, came })
}
