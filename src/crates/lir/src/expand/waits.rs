//! Runs that wait for the end of another: a task that calls one which has a run of its own (`README.md`, Tasks, 5).

use super::make::{At, Making, Named, named, place};
use super::runs::{Runs, Shared, Waited};
use crate::node::*;
use crate::program::Called;
use crate::{LTy, Prim};
use spec_lang_ir::{FnId, RuleId};
use std::collections::BTreeMap;

/// Makes what a run does to those that wait for it, and what a run does that has to wait. `awaits`: the sites of calls,
/// each with the task that it calls.
pub(super) fn make(m: &mut Making<'_>, shared: &Shared<'_>, awaits: &BTreeMap<u32, RuleId>, runs: &mut [Runs]) {
    let Some(waited) = &shared.waited else { return };
    let at = m.at(super::nowhere(), "kernel");
    let all: &[Runs] = runs;
    let mut called = Vec::new();
    for r in all {
        let sites: Vec<u32> = awaits.iter().filter(|(_, t)| **t == r.task).map(|(site, _)| *site).collect();
        called.push(if sites.is_empty() {
            None
        } else {
            Some(Called { waits: entry(m, shared, waited, r), ended: ended(m, shared, waited, r, &sites, all) })
        });
    }
    let blocked = blocked(m, at, waited, all);
    let hold: Vec<Option<RuleId>> =
        all.iter().map(|r| (!r.awaits.is_empty()).then(|| hold(m, waited, r, blocked))).collect();
    for ((r, called), hold) in runs.iter_mut().zip(called).zip(hold) {
        (r.called, r.hold) = (called, hold);
    }
}

/// `fn (site, key) -> Entry`: the call at this site waits for the run of this key.
fn entry(m: &mut Making<'_>, shared: &Shared<'_>, waited: &Waited, r: &Runs) -> FnId {
    let at = m.at(m.lir.rule(r.task).info.span, "task");
    let params = [named("site", LTy::Int), r.key_param()];
    let on = waited.on(at, r.task, at.local(&params[1]));
    let of = std::iter::once(at.local(&params[0])).chain(on).collect();
    let body = at.variant(&shared.entry, shared.waits, of);
    m.func(at, &format!("{}_waits", r.name), &params, body)
}

/// `rule (key, gave)`: in every journal that has a call wait for this run stands what it gave, and each run that waited for
/// it goes on. `sites`: where the task is called.
fn ended(m: &mut Making<'_>, shared: &Shared<'_>, waited: &Waited, r: &Runs, sites: &[u32], all: &[Runs]) -> RuleId {
    let at = m.at(m.lir.rule(r.task).info.span, "task");
    let params = [r.key_param(), named("gave", LTy::Outcome(Box::new(r.result.clone())))];
    let (this, bind) = at.let_("this", waited.on(at, r.task, at.local(&params[0])).unwrap_or_else(|| at.unit()));
    let end = End { at, shared, waited, this, gave: params[1].clone() };
    let mut stmts = vec![bind];
    for w in all {
        let here: Vec<u32> = sites.iter().copied().filter(|site| w.awaits.contains(site)).collect();
        if !here.is_empty() {
            stmts.extend(w.each_caller(at, &end.this, |key| end.tell(w, key, &here)));
        }
    }
    m.rule(at, &format!("{}_ended", r.name), &params, at.value(stmts, LTy::Unit))
}

/// The end of a run.
struct End<'a> {
    at: At,
    shared: &'a Shared<'a>,
    waited: &'a Waited,
    /// Which run.
    this: Named,
    gave: Named,
}

impl End<'_> {
    /// What it does to the run `key` of `w`, whose journal has a call wait for it at one of these sites.
    fn tell(&self, w: &Runs, key: &Named, sites: &[u32]) -> Vec<Stmt> {
        let at = self.at;
        let entry = &self.shared.entry;
        let (run, bind) = at.let_("run", w.one(at, key));
        let field = |name| at.field(&w.run, at.local(&run), name);
        let path = named("path", LTy::list(LTy::Int));
        let paths = at.prim(Prim::MapKeys, vec![field("journal")], LTy::list(path.1.clone()));
        let noted = at.prim(Prim::MapIndex, vec![field("journal"), at.local(&path)], entry.ty());
        let put = |site: u32| {
            let given = at.variant(entry, site as usize, vec![at.local(&self.gave)]);
            at.assign(w.in_journal(at, key, &path, self.shared), given)
        };
        let stands = |mut of: Vec<Expr>| {
            let (on, site) = (of.pop().unwrap_or_else(|| at.unit()), of.pop().unwrap_or_else(|| at.unit()));
            // Each site has a type of its own.
            let which = sites.iter().map(|n| at.when(at.eq(site.clone(), at.int(*n)), vec![put(*n)])).collect();
            at.value(vec![at.when(at.eq(on, at.local(&self.this)), which)], LTy::Unit)
        };
        let waits = at.arm(entry, self.shared.waits, stands);
        let other = Arm { pat: Pat::default(), value: at.unit() };
        let look = at.s(StmtKind::Expr(at.choose(noted, vec![waits, other])));
        let is_waiting = at.prim(Prim::ListContains, vec![field("waits"), at.local(&self.this)], LTy::Bool);
        let mut on = w.write(at, key, w.awakes(at, Some(self.waited)));
        on.extend(w.moves(at, key));
        vec![bind, at.for_(&path, paths, vec![look]), at.when(is_waiting, on)]
    }
}

/// `rule (key, on, until) -> Bool`.
fn hold(m: &mut Making<'_>, waited: &Waited, r: &Runs, blocked: FnId) -> RuleId {
    let at = m.at(m.lir.rule(r.task).info.span, "task");
    let params = [r.key_param(), named("on", waited.list()), named("until", LTy::option(LTy::Time))];
    let [key, on, until] = &params;
    let mut stmts = r.write(at, key, vec![("waits", at.local(on)), ("sleeps", at.local(until))]);
    stmts.extend(r.moves(at, key));
    // Who nobody waits for is never the last of a circle.
    let last = match waited.on(at, r.task, at.local(key)) {
        Some(this) => at.call_fn(blocked, vec![this], LTy::Bool),
        None => at.bool(false),
    };
    stmts.push(at.ret(last));
    m.rule(at, &format!("{}_hold", r.name), &params, at.value(stmts, LTy::Bool))
}

/// `fn (from: Waited) -> Bool`: this run waits, and so does each that it waits for, and those that they wait for, none of
/// them until some time.
fn blocked(m: &mut Making<'_>, at: At, waited: &Waited, runs: &[Runs]) -> FnId {
    let waits_for = waits_for(m, at, waited, runs);
    let (one, all) = (waited.ty(), waited.list());
    let from = named("from", one.clone());
    let of = |n: &Named| place(PlaceRoot::Local(n.0.clone()), Vec::new(), n.1.clone());
    let (seen, bind_seen) = at.var("seen", at.e(ExprKind::SetOf(vec![at.local(&from)]), LTy::set(one.clone())));
    let (todo, bind_todo) = at.var("todo", at.e(ExprKind::List(vec![at.local(&from)]), all.clone()));
    let first = at.prim(Prim::ListIndex, vec![at.local(&todo), at.int(0)], one.clone());
    let (next, bind_next) = at.let_("next", at.call_fn(waits_for, vec![first], all));
    let size = |of: &Named| at.prim(Prim::ListSize, vec![at.local(of)], LTy::Int);
    let on = named("on", one);
    let is_new = at.not(at.prim(Prim::SetContains, vec![at.local(&seen), at.local(&on)], LTy::Bool));
    let add = vec![
        at.mutate(of(&seen), Prim::SetInsert, vec![at.local(&on)]),
        at.mutate(of(&todo), Prim::ListPush, vec![at.local(&on)]),
    ];
    let body = vec![
        bind_next,
        at.when(at.eq(size(&next), at.int(0)), vec![at.ret(at.bool(false))]),
        at.mutate(of(&todo), Prim::ListRemove, vec![at.int(0)]),
        at.for_(&on, at.local(&next), vec![at.when(is_new, add)]),
    ];
    let more = at.prim(Prim::IntGt, vec![size(&todo), at.int(0)], LTy::Bool);
    let go = at.s(StmtKind::While { cond: more, body: at.block(body) });
    let body = at.value(vec![bind_seen, bind_todo, go, at.ret(at.bool(true))], LTy::Bool);
    m.func(at, "blocked", &[from], body)
}

/// `fn (of: Waited) -> List[Waited]`: which runs this one waits for with no end to that but theirs; none where it may go
/// on by itself.
fn waits_for(m: &mut Making<'_>, at: At, waited: &Waited, runs: &[Runs]) -> FnId {
    let none = || at.nothing(waited.list());
    let arms = waited.of.iter().enumerate().map(|(tag, task)| {
        at.arm(&waited.sum, tag, |mut key| {
            let Some(r) = runs.iter().find(|r| r.task == *task).filter(|r| !r.awaits.is_empty()) else {
                return none();
            };
            let known = vec![r.all(at), key.pop().unwrap_or_else(|| at.unit())];
            let run = named("run", r.run.ty());
            let field = |name| at.field(&r.run, at.local(&run), name);
            let waits = at.if_some(m.lir.option_type, field("sleeps"), "until", none(), field("waits"));
            at.if_some(m.lir.option_type, at.prim(Prim::MapGet, known, LTy::option(r.run.ty())), "run", waits, none())
        })
    });
    let of = named("of", waited.ty());
    let body = at.choose(at.local(&of), arms.collect());
    m.func(at, "waits_for", &[of], body)
}
