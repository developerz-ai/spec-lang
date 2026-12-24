//! `@given(a, b)`: a test behind another item. A rule puts the end of that test over the world that stands there
//! (`README.md`, Given worlds), so a runtime only runs the test and calls it.

use super::make::{At, Making, Named, id32, named, place};
use crate::node::*;
use crate::program::*;
use crate::{LTy, Lir, Prim};
use spec_lang_ir::{EngineOp, ModuleId, StateId};
use spec_lang_syntax::Span;
use std::collections::{BTreeMap, BTreeSet};

/// The first item that says something of the world: a pretend is installed before all of them.
fn first(given: &[Given]) -> usize {
    given.iter().take_while(|g| matches!(g, Given::Install { .. })).count()
}

fn is_test(g: &Given) -> bool {
    matches!(g, Given::Test(_))
}

pub(super) fn is_joined(lir: &Lir) -> bool {
    let mut all = lir.tests.iter().map(|t| &t.given).chain(lir.laws.iter().map(|l| &l.given));
    all.any(|given| given.iter().skip(first(given) + 1).any(is_test))
}

/// What the items before a test have settled, as far as the program says it.
#[derive(Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Before {
    /// The modules with a state that one of them wrote.
    modules: BTreeSet<ModuleId>,
    /// The devices, by their registers, of which one of them set some.
    devices: BTreeSet<StateId>,
    /// One of them set the clock.
    clock: bool,
}

/// `replies`: the tables of kept replies.
pub(super) fn join(m: &mut Making<'_>, replies: &[StateId]) {
    let mut made = Made::new();
    for t in 0..m.lir.tests.len() {
        let (span, mut given) = (m.lir.tests[t].info.span, std::mem::take(&mut m.lir.tests[t].given));
        items(m, replies, &mut made, span, &mut given);
        m.lir.tests[t].given = given;
    }
    for l in 0..m.lir.laws.len() {
        let (span, mut given) = (m.lir.laws[l].info.span, std::mem::take(&mut m.lir.laws[l].given));
        items(m, replies, &mut made, span, &mut given);
        m.lir.laws[l].given = given;
    }
}

/// The call of the rule for each [`Before`], and the state behind each of the names there.
type Made = BTreeMap<Before, (Expr, Vec<(String, StateId)>)>;

/// The items of one `@given`, on the test or the law whose name stands at `span`.
fn items(m: &mut Making<'_>, replies: &[StateId], made: &mut Made, span: Span, given: &mut [Given]) {
    let mut before = Before::default();
    let first = first(given);
    for (i, g) in given.iter_mut().enumerate().skip(first) {
        match g {
            Given::Place { place, .. } => {
                if let PlaceRoot::State(s) = &place.root {
                    match m.lir.state(*s) {
                        State { role: StateRole::Device, .. } => _ = before.devices.insert(*s),
                        state => _ = before.modules.insert(state.info.module),
                    }
                }
            }
            Given::Do(call) => {
                let sets = [EngineOp::ClockAt, EngineOp::ClockAdvance];
                before.clock |= matches!(&call.kind, ExprKind::Engine { op, .. } if sets.contains(op));
            }
            Given::Test(test) if i > first => {
                if !made.contains_key(&before) {
                    let at = m.at(span, "given");
                    let call = over(m, at, &before, replies);
                    made.insert(before.clone(), call);
                }
                let (call, takes) = made[&before].clone();
                *g = Given::Join { test: *test, takes, call };
            }
            Given::Test(_) | Given::Join { .. } | Given::Install { .. } => {}
        }
    }
}

/// What a rule for one [`Before`] is made of.
struct Over<'a> {
    at: At,
    lir: &'a Lir,
    params: Vec<Named>,
    takes: Vec<StateId>,
    /// How its parameters begin.
    end: String,
}

impl Over<'_> {
    /// What the test left in `s`.
    fn end(&mut self, s: StateId) -> Expr {
        let i = self.takes.iter().position(|t| *t == s).unwrap_or_else(|| {
            self.params.push((format!("{}{}", self.end, self.takes.len()), self.lir.state(s).ty.clone()));
            self.takes.push(s);
            self.takes.len() - 1
        });
        self.at.local(&self.params[i])
    }
    fn stands(&self, s: StateId) -> Expr {
        self.at.state(s, &self.lir.state(s).ty)
    }
    /// What `s` is in a world that begins.
    fn began(&self, s: StateId) -> Expr {
        let (at, state) = (self.at, self.lir.state(s));
        let kind = match (&state.init, &state.ty) {
            (Some(init), _) => return init.clone(),
            (None, LTy::Set(_)) => ExprKind::SetOf(Vec::new()),
            (None, LTy::Map(..)) => ExprKind::MapOf(Vec::new()),
            (None, LTy::List(_)) => ExprKind::List(Vec::new()),
            (None, _) => ExprKind::None,
        };
        at.e(kind, state.ty.clone())
    }
    fn write(&self, s: StateId, value: Expr) -> Stmt {
        self.at.assign(place(PlaceRoot::State(s), Vec::new(), value.ty.clone()), value)
    }
    /// Two items say different things, and nothing says which is meant.
    fn clash(&self, when: Expr) -> Stmt {
        self.at.when(when, vec![self.twice()])
    }
    fn twice(&self) -> Stmt {
        self.at.s(StmtKind::Expr(self.at.fail("Twice")))
    }
    fn differ(&self, pairs: Vec<(Expr, Expr)>) -> Expr {
        let mut pairs = pairs.into_iter().map(|(a, b)| self.at.not(self.at.eq(a, b)));
        let first = pairs.next().unwrap_or_else(|| self.at.bool(false));
        pairs.fold(first, |a, b| self.at.logic(Logic::Or, a, b))
    }
}

/// A rule of the end of some states, which fails where the test and an item before it say different things: its call, and
/// the state behind each of the names there.
fn over(m: &mut Making<'_>, at: At, before: &Before, replies: &[StateId]) -> (Expr, Vec<(String, StateId)>) {
    let end = m.unused("end");
    let key = (m.unused("key"), LTy::Never);
    let (one, other) = (m.unused("one"), m.unused("other"));
    let mut o = Over { at, lir: m.lir, params: Vec::new(), takes: Vec::new(), end };
    let mut body = Vec::new();

    // Every module that the test left other than it began.
    let mut modules: BTreeMap<ModuleId, Vec<StateId>> = BTreeMap::new();
    for (i, s) in o.lir.states.iter().enumerate().filter(|(_, s)| s.role == StateRole::Program) {
        modules.entry(s.info.module).or_default().push(StateId(id32(i)));
    }
    for (module, own) in modules {
        let ends: Vec<Expr> = own.iter().map(|s| o.end(*s)).collect();
        let with = |of: &dyn Fn(StateId) -> Expr| own.iter().map(|s| of(*s)).zip(ends.iter().cloned()).collect();
        let began: Vec<(Expr, Expr)> = with(&|s| o.began(s));
        let clash = o.differ(with(&|s| o.stands(s)));
        let given = own.iter().map(|s| (o.stands(*s), o.began(*s))).collect();
        let known = before.modules.contains(&module);
        let clash = if known { clash } else { at.logic(Logic::And, o.differ(given), clash) };
        let mut then = vec![o.clash(clash)];
        then.extend(own.iter().zip(&ends).map(|(s, end)| o.write(*s, end.clone())));
        let since = o.lir.kernel.iter().flat_map(|k| &k.since).filter(|s| own.contains(&s.state)).map(|s| s.since);
        for s in since.collect::<Vec<_>>() {
            let end = o.end(s);
            then.push(o.write(s, end));
        }
        body.push(at.when(o.differ(began), then));
    }

    // Two that own equal values own the same ones, as they agree on the states that say so.
    let ledgers = (0..).map(StateId).zip(&o.lir.states).filter(|(_, s)| matches!(s.role, StateRole::Ledger(_)));
    for (s, _) in ledgers.collect::<Vec<_>>() {
        body.extend(owned(&mut o, s, &one, &other));
    }

    // A device that is not as it was or was told something.
    for Device { registers, writes, .. } in o.lir.devices.clone() {
        let both = [registers, writes];
        let ends = both.map(|s| o.end(s));
        let with = |of: &dyn Fn(StateId) -> Expr| both.iter().map(|s| of(*s)).zip(ends.iter().cloned()).collect();
        let began: Vec<(Expr, Expr)> = with(&|s| o.began(s));
        let clash = o.differ(with(&|s| o.stands(s)));
        let given = both.iter().map(|s| (o.stands(*s), o.began(*s))).collect();
        let given = if before.devices.contains(&registers) { at.bool(true) } else { o.differ(given) };
        let [now, told] = ends.clone();
        let all = at.prim(Prim::ListConcat, vec![o.stands(writes), told.clone()], told.ty);
        let changes = vec![o.clash(given), o.write(registers, now), o.write(writes, all)];
        body.push(at.when(at.logic(Logic::And, o.differ(began), clash), changes));
    }

    // The replies that a rule has kept go with what its calls did.
    for s in replies {
        let LTy::Map(of, kept) = o.lir.state(*s).ty.clone() else { continue };
        let (end, stands) = (o.end(*s), o.stands(*s));
        let k = (key.0.clone(), *of);
        let ends = at.prim(Prim::MapIndex, vec![end.clone(), at.local(&k)], (*kept).clone());
        let one = at.prim(Prim::MapIndex, vec![stands.clone(), at.local(&k)], (*kept).clone());
        let entry = place(PlaceRoot::State(*s), vec![PlaceStep::MapKey(at.local(&k))], (*kept).clone());
        let known = at.prim(Prim::MapHas, vec![stands, at.local(&k)], LTy::Bool);
        let keep = StmtKind::If {
            cond: known,
            then: at.block(vec![o.clash(o.differ(vec![(one, ends.clone())]))]),
            els: Some(at.block(vec![at.assign(entry, ends)])),
        };
        let keys = at.prim(Prim::MapKeys, vec![end], LTy::list(k.1.clone()));
        body.push(at.for_(&k, keys, vec![at.s(keep)]));
    }

    // The clock, when the test moved it.
    if let Some((now, set, counters)) = o.lir.kernel.as_ref().map(|k| (k.now, k.set, k.counters)) {
        let (end, stands, zero) = (o.end(now), o.stands(now), at.e(ExprKind::Int(0), LTy::Time));
        let moved = o.differ(vec![(end.clone(), zero.clone())]);
        let moved = at.logic(Logic::And, moved, o.differ(vec![(end.clone(), stands.clone())]));
        let then = if before.clock {
            vec![o.twice()]
        } else {
            let to = at.s(StmtKind::Expr(at.call_rule(set, vec![end], LTy::Unit)));
            vec![o.clash(o.differ(vec![(stands, zero)])), to]
        };
        body.push(at.when(moved, then));
        body.extend(commits(&mut o, counters));
    }
    let Over { params, takes, .. } = o;
    let rule = m.rule(at, "joined", &params, at.value(body, LTy::Unit));
    let names = params.iter().map(|(name, _)| name.clone());
    (at.call_rule(rule, at.locals(&params), LTy::Unit), names.zip(takes).collect())
}

/// Each value enters the ledger `s` until it stands there as often as at the end of the test.
fn owned(o: &mut Over<'_>, s: StateId, one: &str, other: &str) -> Option<Stmt> {
    let LTy::List(of) = o.lir.state(s).ty.clone() else { return None };
    let (at, end, stands) = (o.at, o.end(s), o.stands(s));
    let (one, other) = (named(one, (*of).clone()), named(other, (*of).clone()));
    let times = |all: Expr| {
        let same = LambdaBody::Expr(at.eq(at.local(&other), at.local(&one)));
        let same = Lambda { params: vec![other.clone()], captures: vec![one.clone()], result: LTy::Bool, body: same };
        let same = at.e(ExprKind::Lambda(Box::new(same)), LTy::func(vec![(*of).clone()], LTy::Bool));
        let ty = all.ty.clone();
        at.prim(Prim::ListSize, vec![at.prim(Prim::ListFilter, vec![all, same], ty)], LTy::Int)
    };
    let fewer = at.prim(Prim::IntLt, vec![times(stands.clone()), times(end.clone())], LTy::Bool);
    let list = stands.ty.clone();
    let more = at.e(ExprKind::List(vec![at.local(&one)]), list.clone());
    let more = at.prim(Prim::ListConcat, vec![stands, more], list.clone());
    let more = at.prim(Prim::ListSort, vec![more, at.bool(false)], list);
    Some(at.for_(&one, end, vec![at.when(fewer, vec![o.write(s, more)])]))
}

/// The number of the next commit is the larger one.
fn commits(o: &mut Over<'_>, counters: StateId) -> Option<Stmt> {
    let LTy::Named(ty) = o.lir.state(counters).ty else { return None };
    let TypeDef::Record { fields } = &o.lir.ty(ty).def else { return None };
    let index = id32(fields.iter().position(|f| f.name == "commits")?);
    let at = o.at;
    let commits = |recv: Expr| {
        let kind = ExprKind::Field { recv: Box::new(recv), ty, index, name: "commits".into() };
        at.e(kind, LTy::Int)
    };
    let (end, stands) = (o.end(counters), o.stands(counters));
    let most = at.prim(Prim::IntMax, vec![commits(stands), commits(end)], LTy::Int);
    let path = vec![PlaceStep::Field { ty, index }];
    Some(at.assign(place(PlaceRoot::State(counters), path, LTy::Int), most))
}
