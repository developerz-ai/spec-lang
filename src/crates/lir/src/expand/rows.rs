//! Rows that not every caller may change or see, as ordinary code (`README.md`, Rows).
//!
//! | Made | Is |
//! |---|---|
//! | `<state>_may_<op>` | whether the caller may do that with a row |
//! | `<state>_may_become` | the same of every row that a write of the whole state changes |
//! | `<state>_seen` | the rows that the caller may read |
//! | `<fn>_seen` | a `fn` that another with an `@access` calls, over the rows that its caller may read |
//! | `called_by`, `<rule>_for` | who calls, for a rule that does not say it and writes rows for whoever called |

use super::make::{At, Making, Named, flat, id32, named, place};
use crate::node::*;
use crate::program::*;
use crate::rewrite::{Rewrite, inside, statements};
use crate::{LTy, Lir, Prim, walk};
use spec_lang_diag::Diag;
use spec_lang_ir::{FnId, RowGrant, RowOp, RowOps, RuleId, RuleKind, StateId, Who};
use std::collections::{BTreeMap, BTreeSet};

/// The parameter that is the caller.
const CALLER: &str = "by";

/// One state with an `@access`.
struct Table {
    state: StateId,
    ty: LTy,
    key: LTy,
    row: LTy,
    caller: LTy,
    create: FnId,
    update: FnId,
    remove: FnId,
    become_: FnId,
    seen: FnId,
}

pub(super) fn make(m: &mut Making<'_>) -> Result<(), Vec<Diag>> {
    if m.lir.rows.is_empty() {
        return Ok(());
    }
    let tables = (0..m.lir.rows.len()).filter_map(|i| table(m, i)).collect::<Vec<_>>();
    writes(m, &tables)?;
    queries(m, &tables)
}

fn table(m: &mut Making<'_>, i: usize) -> Option<Table> {
    let Rows { state, grants } = m.lir.rows[i].clone();
    let info = &m.lir.state(state).info;
    let (name, span) = (flat(info), info.span);
    let ty = m.lir.state(state).ty.clone();
    let LTy::Map(key, row) = ty.clone() else { return None };
    let caller = caller_of(m.lir, &row, &grants)?;
    let at = m.at(span, "access");
    let (by, one) = (named(CALLER, caller.clone()), named("row", (*row).clone()));
    let may = |m: &mut Making<'_>, name: &str, does: &dyn Fn(RowOps) -> bool| {
        let clauses = grants.iter().filter(|g| does(g.ops));
        let all: Vec<Expr> = clauses.filter_map(|g| holds(m.lir, at, g.who, &by, &one)).collect();
        let any = all.into_iter().reduce(|a, b| at.logic(Logic::Or, a, b)).unwrap_or_else(|| at.bool(false));
        m.func(at, name, &[by.clone(), one.clone()], any)
    };
    let [create, update, remove] = [RowOp::Create, RowOp::Update, RowOp::Remove]
        .map(|op| may(m, &format!("{name}_may_{}", op.as_str()), &|ops| ops.allows(op)));
    let read = may(m, &format!("{name}_may_read"), &|ops| ops.read);
    let mut t = Table { state, ty, key: *key, row: *row, caller, create, update, remove, become_: create, seen: read };
    t.become_ = become_(m, at, &name, &t);
    t.seen = seen(m, at, &name, &t, read);
    Some(t)
}

/// The type of who calls: every clause asks about the same.
fn caller_of(lir: &Lir, row: &LTy, grants: &[RowGrant]) -> Option<LTy> {
    match grants.first()?.who {
        Who::Field(i) => Some(field(lir, row, i)?.1),
        Who::Subject(s) => lir.func(s.f).params.first().map(|p| p.ty.clone()),
    }
}

fn field(lir: &Lir, row: &LTy, i: u32) -> Option<Named> {
    let LTy::Named(t) = row else { return None };
    let TypeDef::Record { fields } = &lir.ty(*t).def else { return None };
    fields.get(i as usize).map(|f| named(&f.name, f.ty.clone()))
}

/// Whether the caller is who this says. A subject that fails is one that says no.
fn holds(lir: &Lir, at: At, who: Who, by: &Named, row: &Named) -> Option<Expr> {
    Some(match who {
        Who::Field(index) => {
            let (LTy::Named(ty), (name, of)) = (&row.1, field(lir, &row.1, index)?) else { return None };
            let kind = ExprKind::Field { recv: Box::new(at.local(row)), ty: *ty, index, name };
            at.eq(at.e(kind, of), at.local(by))
        }
        Who::Subject(s) => {
            let args = std::iter::once(at.local(by)).chain(s.takes_row.then(|| at.local(row))).collect();
            let value = Box::new(at.call_fn(s.f, args, LTy::Bool));
            at.e(ExprKind::Else { value, fallback: Box::new(at.bool(false)), unwrap: false }, LTy::Bool)
        }
    })
}

/// `fn (by, new: Map[K, R]) -> Bool`: may every row that differs in `new` become what it is there?
fn become_(m: &mut Making<'_>, at: At, name: &str, t: &Table) -> FnId {
    let option = m.lir.option_type;
    let (by, new) = (named(CALLER, t.caller.clone()), named("new", t.ty.clone()));
    let (key, now) = (named("key", t.key.clone()), named("now", t.row.clone()));
    let old = || at.state(t.state, &t.ty);
    let keys = |of: Expr| at.prim(Prim::MapKeys, vec![of], LTy::list(t.key.clone()));
    let row = |of: Expr| at.prim(Prim::MapIndex, vec![of, at.local(&key)], t.row.clone());
    let may = |f: FnId, row: Expr| at.call_fn(f, vec![at.local(&by), row], LTy::Bool);
    let no = |may: Expr| at.when(at.not(may), vec![at.ret(at.bool(false))]);
    let there = at.prim(Prim::MapGet, vec![at.local(&new), at.local(&key)], LTy::option(t.row.clone()));
    let same = at.logic(Logic::Or, at.eq(at.local(&now), row(old())), may(t.update, row(old())));
    let kept = at.if_some(option, there, &now.0, same, may(t.remove, row(old())));
    let had = at.prim(Prim::MapHas, vec![old(), at.local(&key)], LTy::Bool);
    let made = at.logic(Logic::Or, had, may(t.create, row(at.local(&new))));
    let body = vec![
        at.for_(&key, keys(old()), vec![no(kept)]),
        at.for_(&key, keys(at.local(&new)), vec![no(made)]),
        at.ret(at.bool(true)),
    ];
    let body = at.value(body, LTy::Bool);
    m.func(at, &format!("{name}_may_become"), &[by.clone(), new.clone()], body)
}

/// `fn (by) -> Map[K, R]`: the rows that `read` lets the caller see.
fn seen(m: &mut Making<'_>, at: At, name: &str, t: &Table, read: FnId) -> FnId {
    let (by, key) = (named(CALLER, t.caller.clone()), named("key", t.key.clone()));
    let all = || at.state(t.state, &t.ty);
    let (out, start) = at.var("out", at.e(ExprKind::MapOf(Vec::new()), t.ty.clone()));
    let (row, bind) = at.let_("row", at.prim(Prim::MapIndex, vec![all(), at.local(&key)], t.row.clone()));
    let to = place(PlaceRoot::Local(out.0.clone()), vec![PlaceStep::MapKey(at.local(&key))], t.row.clone());
    let may = at.call_fn(read, vec![at.local(&by), at.local(&row)], LTy::Bool);
    let put = at.when(may, vec![at.assign(to, at.local(&row))]);
    let keys = at.prim(Prim::MapKeys, vec![all()], LTy::list(t.key.clone()));
    let body = at.value(vec![start, at.for_(&key, keys, vec![bind, put]), at.ret(at.local(&out))], t.ty.clone());
    m.func(at, &format!("{name}_seen"), std::slice::from_ref(&by), body)
}

// ---- writes ----

/// Before each write of a row, in a rule for which somebody calls: may they?
fn writes(m: &mut Making<'_>, tables: &[Table]) -> Result<(), Vec<Diag>> {
    let of: Vec<StateId> = tables.iter().map(|t| t.state).collect();
    let direct: Vec<BTreeSet<StateId>> = m.lir.rules.iter().map(|r| written(r, &of)).collect();
    let calls: Vec<BTreeSet<RuleId>> = m.lir.rules.iter().map(called).collect();
    let says = |r: usize| m.lir.rules[r].params.iter().find(|p| p.name == CALLER).map(|p| p.ty.clone());
    // The rules that name no caller and write rows, by themselves or by such a rule.
    let mut quiet: BTreeSet<usize> =
        (0..direct.len()).filter(|r| !direct[*r].is_empty() && says(*r).is_none()).collect();
    while let Some(r) = (0..calls.len())
        .find(|r| !quiet.contains(r) && says(*r).is_none() && calls[*r].iter().any(|c| quiet.contains(&c.index())))
    {
        quiet.insert(r);
    }
    // Who calls one of them, for the type that this caller has.
    let mut callers: BTreeMap<usize, LTy> = BTreeMap::new();
    let mut errors = Vec::new();
    for (r, calls) in calls.iter().enumerate() {
        let Some(ty) = says(r).filter(|_| calls.iter().any(|c| quiet.contains(&c.index()))) else { continue };
        if m.lir.rules[r].kind == RuleKind::Task {
            let what = "a step of a task that writes rows for who called it, and names no caller itself";
            let info = &m.lir.rules[r].info;
            errors.push(Diag::unsupported(info.span, what).with_decl(info.qualified.clone()));
        }
        callers.insert(r, ty);
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    let mut told: Vec<(LTy, StateId)> = Vec::new();
    for ty in callers.values() {
        if told.iter().all(|(t, _)| t != ty) {
            let at = m.at(m.lir.state(of[0]).info.span, "access");
            told.push((ty.clone(), m.state(at, "called_by", LTy::option(ty.clone()), Some(at.none(ty.clone())))));
        }
    }
    let mut made: BTreeMap<(usize, usize), RuleId> = BTreeMap::new();
    let (kept, who, row) = (m.unused("asked"), m.unused("who"), m.unused("row"));
    for r in 0..direct.len() {
        let caller = says_of(m.lir, r);
        if let (Some(ty), Some(_)) = (&caller, callers.get(&r)) {
            let i = told.iter().position(|(t, _)| t == ty).unwrap_or(0);
            for q in calls[r].iter().map(|c| c.index()).filter(|c| quiet.contains(c)) {
                made.entry((q, i)).or_insert_with(|| on_behalf(m, RuleId(id32(q)), &told[i]));
            }
        }
        let by = match &caller {
            Some(ty) => Some(By::Said(ty.clone())),
            None => (quiet.contains(&r) && !told.is_empty()).then_some(By::Told),
        };
        let Some(by) = by else { continue };
        let Some(e) = m.lir.rules[r].body.expr_mut() else { continue };
        let mut body = std::mem::replace(e, Expr::new(ExprKind::Unit, LTy::Unit, e.span));
        let quietly = caller.as_ref().and_then(|ty| told.iter().position(|(t, _)| t == ty));
        let (made, told) = (&made, &told);
        let names = (kept.clone(), who.clone(), row.clone());
        Asks { m, tables, by, told, made, quietly, names, kept: 0 }.expr(&mut body);
        if let Some(e) = m.lir.rules[r].body.expr_mut() {
            *e = body;
        }
    }
    Ok(())
}

fn says_of(lir: &Lir, r: usize) -> Option<LTy> {
    lir.rules[r].params.iter().find(|p| p.name == CALLER).map(|p| p.ty.clone())
}

/// Which of these states the body of `r` writes itself.
fn written(r: &Rule, of: &[StateId]) -> BTreeSet<StateId> {
    let mut out = BTreeSet::new();
    let Some(body) = r.body.expr() else { return out };
    walk::stmts(body, &mut |s| {
        if let StmtKind::Assign { place, .. } | StmtKind::Mutate { place, .. } = &s.kind
            && let PlaceRoot::State(state) = place.root
            && of.contains(&state)
        {
            out.insert(state);
        }
    });
    out
}

fn called(r: &Rule) -> BTreeSet<RuleId> {
    let mut out = BTreeSet::new();
    if let Some(body) = r.body.expr() {
        walk::exprs(body, &mut |e| {
            if let ExprKind::CallRule { rule, .. } = &e.kind {
                out.insert(*rule);
            }
        });
    }
    out
}

/// `rule r_for(by, ..)`: `r`, with `called_by` set to `by` while it runs. A refusal undoes that with everything else.
fn on_behalf(m: &mut Making<'_>, r: RuleId, (ty, told): &(LTy, StateId)) -> RuleId {
    let of = m.lir.rule(r);
    let (span, result, name) = (of.info.span, of.result.clone(), flat(&of.info));
    let params: Vec<Named> = of.params.iter().map(|p| named(&p.name, p.ty.clone())).collect();
    let defaults: Vec<Option<Expr>> = of.params.iter().map(|p| p.default.clone()).collect();
    let at = m.at(span, "access");
    let by = named(CALLER, ty.clone());
    let option = LTy::option(ty.clone());
    let set = |v: Expr| at.assign(place(PlaceRoot::State(*told), Vec::new(), option.clone()), v);
    let (before, keep) = at.let_("before", at.state(*told, &option));
    let call = at.call_rule(r, at.locals(&params), result.clone());
    let mut stmts = vec![keep, set(at.some(at.local(&by)))];
    if result == LTy::Unit {
        stmts.extend([at.s(StmtKind::Expr(call)), set(at.local(&before))]);
    } else {
        let (gave, bind) = at.let_("gave", call);
        stmts.extend([bind, set(at.local(&before)), at.ret(at.local(&gave))]);
    }
    let all: Vec<Named> = std::iter::once(by).chain(params).collect();
    let rule = m.rule(at, &format!("{name}_for"), &all, at.value(stmts, result));
    for (p, default) in m.lir.rules[rule.index()].params.iter_mut().skip(1).zip(defaults) {
        p.default = default;
    }
    rule
}

enum By {
    /// The rule has a parameter for it.
    Said(LTy),
    /// Whoever called says it, if anybody did.
    Told,
}

/// Asks before the writes of one rule, and tells the rules that it calls for whom.
struct Asks<'a, 'b> {
    m: &'a mut Making<'b>,
    tables: &'a [Table],
    by: By,
    told: &'a [(LTy, StateId)],
    made: &'a BTreeMap<(usize, usize), RuleId>,
    /// Which of `told` this rule sets for those that it calls.
    quietly: Option<usize>,
    /// The beginnings of the names it gives.
    names: (String, String, String),
    kept: u32,
}

impl Rewrite for Asks<'_, '_> {
    fn expr(&mut self, e: &mut Expr) {
        inside(e, self);
        let ExprKind::CallRule { rule, args } = &mut e.kind else { return };
        let to = self.quietly.and_then(|i| Some((i, *self.made.get(&(rule.index(), i))?)));
        if let (Some((i, to)), By::Said(_)) = (to, &self.by) {
            *rule = to;
            let at = At { span: e.span, via: e.via };
            args.insert(0, Some(at.local(&named(CALLER, self.told[i].0.clone()))));
        }
    }

    fn block(&mut self, b: &mut Block) {
        statements(b, self);
        for s in std::mem::take(&mut b.stmts) {
            self.write(s, &mut b.stmts);
        }
    }
}

impl Asks<'_, '_> {
    fn write(&mut self, mut s: Stmt, out: &mut Vec<Stmt>) {
        let at = At { span: s.span, via: self.m.lir.via(s.via, "access") };
        let (to, args) = match &mut s.kind {
            StmtKind::Assign { place, value } => (place, vec![value]),
            StmtKind::Mutate { place, args, .. } => (place, args.iter_mut().collect()),
            _ => return out.push(s),
        };
        let tables = self.tables;
        let of = |t: &&Table| matches!(to.root, PlaceRoot::State(s) if s == t.state);
        let Some(t) = tables.iter().find(of) else { return out.push(s) };
        // The value, the arguments and the keys run once, in the order the write has them.
        let (n, kept) = (&mut self.kept, &self.names.0);
        let mut keep = |e: &mut Expr| {
            if matches!(e.kind, ExprKind::Local(_) | ExprKind::Int(_) | ExprKind::Text(_) | ExprKind::Variant { .. }) {
                return;
            }
            *n += 1;
            let ty = e.ty.clone();
            let (name, bind) = at.let_(&format!("{kept}{n}"), std::mem::replace(e, at.unit()));
            *e = Expr { ty, ..at.local(&name) };
            out.push(bind);
        };
        args.into_iter().for_each(&mut keep);
        to.path.iter_mut().for_each(|s| match s {
            PlaceStep::Field { .. } => {}
            PlaceStep::MapKey(k) | PlaceStep::ListIndex(k) | PlaceStep::ArrayIndex(k) => keep(k),
        });
        let may = match &self.by {
            By::Said(ty) => self.may(at, t, &s, &at.local(&named(CALLER, ty.clone()))),
            By::Told => match self.told.iter().find(|(ty, _)| *ty == t.caller) {
                Some((ty, told)) => {
                    let who = named(&self.names.1, ty.clone());
                    let asked = self.may(at, t, &s, &at.local(&who));
                    let caller = at.state(*told, &LTy::option(ty.clone()));
                    at.if_some(self.m.lir.option_type, caller, &who.0, asked, at.bool(true))
                }
                None => return out.push(s),
            },
        };
        out.push(at.when(at.not(may), vec![at.s(StmtKind::Expr(at.fail("Missing")))]));
        out.push(s);
    }

    /// Whether `by` may do what `s`, a write in `t`, does.
    fn may(&self, at: At, t: &Table, s: &Stmt, by: &Expr) -> Expr {
        let ask = |f: FnId, row: Expr| at.call_fn(f, vec![by.clone(), row], LTy::Bool);
        let row = named(&self.names.2, t.row.clone());
        let at_key = |k: &Expr, then: Expr, els: Expr| {
            let old = at.state(t.state, &t.ty);
            let there = at.prim(Prim::MapGet, vec![old, k.clone()], LTy::option(t.row.clone()));
            at.if_some(self.m.lir.option_type, there, &row.0, then, els)
        };
        // A row that is not there: the write says so, and one that takes it out does nothing.
        match &s.kind {
            StmtKind::Assign { place, value } => match &place.path[..] {
                [] => at.call_fn(t.become_, vec![by.clone(), value.clone()], LTy::Bool),
                [PlaceStep::MapKey(k)] => at_key(k, ask(t.update, at.local(&row)), ask(t.create, value.clone())),
                [PlaceStep::MapKey(k), ..] => at_key(k, ask(t.update, at.local(&row)), at.bool(true)),
                _ => at.bool(true),
            },
            StmtKind::Mutate { place, args, .. } => match (&place.path[..], args.first()) {
                ([PlaceStep::MapKey(k), ..], _) => at_key(k, ask(t.update, at.local(&row)), at.bool(true)),
                ([], Some(k)) => at_key(k, ask(t.remove, at.local(&row)), at.bool(true)),
                _ => at.bool(true),
            },
            _ => at.bool(true),
        }
    }
}

// ---- answers ----

/// Every `fn` with an `@access` sees of a state the rows that its caller may read, and so does what it calls.
fn queries(m: &mut Making<'_>, tables: &[Table]) -> Result<(), Vec<Diag>> {
    let queries = m.lir.queries.clone();
    let (reach, made, views, refused) = (BTreeMap::new(), BTreeMap::new(), Vec::new(), Vec::new());
    let mut sees = Sees { m, tables, queries: &queries, reach, made, views, refused };
    for f in queries.iter().copied() {
        let views = sees.reach(f);
        let Some(by) = sees.m.lir.func(f).params.iter().find(|p| p.name == CALLER).map(|p| named(CALLER, p.ty.clone()))
        else {
            continue;
        };
        if views.is_empty() {
            continue;
        }
        sees.no_contracts(f);
        let at = sees.m.at(sees.m.lir.func(f).info.span, "access");
        let Body::Expr(e) = &mut sees.m.lir.fns[f.index()].body else { continue };
        let mut body = std::mem::replace(e, Expr::new(ExprKind::Unit, LTy::Unit, e.span));
        sees.views.clone_from(&views);
        sees.expr(&mut body);
        let ty = body.ty.clone();
        let mut stmts: Vec<Stmt> = Vec::new();
        for i in views {
            let t = &tables[i];
            let rows = at.call_fn(t.seen, vec![at.local(&by)], t.ty.clone());
            stmts.push(at.let_(&sees.view(i).0, rows).1);
        }
        stmts.push(at.ret(body));
        sees.m.lir.fns[f.index()].body = Body::Expr(at.value(stmts, ty));
    }
    if sees.refused.is_empty() { Ok(()) } else { Err(sees.refused) }
}

struct Sees<'a, 'b> {
    m: &'a mut Making<'b>,
    tables: &'a [Table],
    queries: &'a [FnId],
    /// Of each `fn`, the tables that it reads, itself or by what it calls that has no `@access`.
    reach: BTreeMap<FnId, Vec<usize>>,
    made: BTreeMap<FnId, FnId>,
    /// The tables that the body under way has as locals.
    views: Vec<usize>,
    refused: Vec<Diag>,
}

impl Sees<'_, '_> {
    /// The local that holds what is seen of a table.
    fn view(&self, i: usize) -> Named {
        let t = &self.tables[i];
        named(&self.m.unused(&format!("{}_seen", self.m.lir.state(t.state).info.name)), t.ty.clone())
    }

    fn reach(&mut self, f: FnId) -> Vec<usize> {
        if let Some(found) = self.reach.get(&f) {
            return found.clone();
        }
        let (mut seen, mut todo, mut out) = (BTreeSet::from([f]), vec![f], BTreeSet::new());
        while let Some(at) = todo.pop() {
            let d = self.m.lir.func(at);
            let mut look = |e: &Expr| {
                walk::exprs(e, &mut |x| match &x.kind {
                    ExprKind::State(s) => out.extend(self.tables.iter().position(|t| t.state == *s)),
                    ExprKind::CallFn { func, .. } if !self.queries.contains(func) && seen.insert(*func) => {
                        todo.push(*func);
                    }
                    _ => {}
                });
            };
            d.body.expr().into_iter().for_each(&mut look);
            d.params.iter().filter_map(|p| p.default.as_ref()).for_each(&mut look);
        }
        let out: Vec<usize> = out.into_iter().collect();
        self.reach.insert(f, out.clone());
        out
    }

    /// A contract sees the same rows as the body it stands around, and stands outside of it here.
    fn no_contracts(&mut self, f: FnId) {
        let d = self.m.lir.func(f);
        if let Some(c) = d.pre.first().or(d.post.first()) {
            let what = "`@pre` and `@post` of a `fn` that sees only the rows its caller may read";
            self.refused.push(Diag::unsupported(c.span, what).with_decl(d.info.qualified.clone()));
        }
    }

    /// `f` over what its caller has seen: the views first, then its own parameters.
    fn over_views(&mut self, f: FnId) -> FnId {
        if let Some(made) = self.made.get(&f) {
            return *made;
        }
        let views = self.reach(f);
        self.no_contracts(f);
        let d = self.m.lir.func(f);
        let (span, name) = (d.info.span, format!("{}_seen", flat(&d.info)));
        let (own, result, check) = (d.params.clone(), d.result.clone(), d.result_check.clone());
        let mut body = d.body.expr().cloned().unwrap_or_else(|| Expr::new(ExprKind::Unit, LTy::Unit, span));
        let at = self.m.at(span, "access");
        let params: Vec<Named> = views.iter().map(|i| self.view(*i)).collect();
        // It is there before its body is, which may call it again.
        let made = self.m.func(at, &name, &params, at.e(ExprKind::Unit, result));
        self.made.insert(f, made);
        let outer = std::mem::replace(&mut self.views, views);
        self.expr(&mut body);
        let mut own = own;
        own.iter_mut().filter_map(|p| p.default.as_mut()).for_each(|e| self.expr(e));
        self.views = outer;
        let d = &mut self.m.lir.fns[made.index()];
        d.params.extend(own);
        (d.body, d.result_check) = (Body::Expr(body), check);
        made
    }
}

impl Rewrite for Sees<'_, '_> {
    fn expr(&mut self, e: &mut Expr) {
        inside(e, self);
        let at = At { span: e.span, via: e.via };
        match &mut e.kind {
            ExprKind::State(s) => {
                let i = self.views.iter().copied().find(|i| self.tables[*i].state == *s);
                if let Some(i) = i {
                    e.kind = ExprKind::Local(self.view(i).0);
                }
            }
            ExprKind::CallFn { func, args } if !self.queries.contains(func) => {
                let views = self.reach(*func);
                if !views.is_empty() {
                    *func = self.over_views(*func);
                    let seen: Vec<Option<Expr>> = views.iter().map(|i| Some(at.local(&self.view(*i)))).collect();
                    args.splice(0..0, seen);
                }
            }
            // What a lambda reads from around it is on its list.
            ExprKind::Lambda(l) => {
                let mut used: BTreeSet<String> = BTreeSet::new();
                let mut look = |x: &Expr| {
                    if let ExprKind::Local(name) = &x.kind {
                        used.insert(name.clone());
                    }
                };
                match &l.body {
                    LambdaBody::Expr(x) => walk::exprs(x, &mut look),
                    LambdaBody::Block(b) => walk::block_exprs(b, &mut look),
                }
                for (name, ty) in self.views.iter().map(|i| self.view(*i)).collect::<Vec<_>>() {
                    if used.contains(&name) && l.captures.iter().all(|(n, _)| *n != name) {
                        l.captures.push((name, ty));
                    }
                }
            }
            _ => {}
        }
    }
}
