//! Flows as ordinary code: around every write that can change a flow's field, what the field was and what it is now, and
//! whether an edge allows it (`README.md`, Flows).
//!
//! A place of a flow is `Hop`s from a state to a record; what the record holds is a tag, a number. Per place the pass makes
//!
//! | Made | Is |
//! |---|---|
//! | `<flow>_tags<d>` | the tag of every record below a value that stands `d` hops down, by the keys on the way |
//! | `<flow>_moved` | the write of the field itself: a move, also to the same variant |
//! | `<flow>_changed` | a write around it: the tags before and after |
//! | `<flow>_forbids` | whether somebody may not make a move of one place, for a rule that is asked at its writes |
//! | `<flow>_forbids_any` | the same of each that a write around them makes, up to one that no edge allows |
//! | `<flow>` | a deadline: the move that nobody calls |

use super::kernel::Clock;
use super::make::{At, Cases, Making, Named, Shape, all_of, id32, named, place};
use crate::names::snake;
use crate::node::*;
use crate::program::*;
use crate::rewrite::{Rewrite, statements};
use crate::ty::ClaimId;
use crate::{DTy, LTy, Lir, Prim, walk};
use spec_lang_diag::Diag;
use spec_lang_ir::{FlowId, FnId, RuleId, SOME_TAG, StateId, TypeId};
use spec_lang_syntax::Span;
use std::collections::{BTreeMap, BTreeSet};

/// One step on the way from a state to each record of a type in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hop {
    Field(u32),
    VariantField { tag: u32, index: u32 },
    MapValue,
    Some,
    TupleItem(u32),
}

/// What stands for a place that is not there, among tags.
const ABSENT: i128 = -1;

/// The places of one flow in one state.
#[derive(Debug)]
pub(super) struct Places {
    pub(super) flow: FlowId,
    /// What the names of its declarations begin with.
    name: String,
    state: StateId,
    hops: Vec<Hop>,
    /// The type of the value each number of hops down, the state's first.
    types: Vec<LTy>,
    /// When an edge has `after`: `Map[keys, Stay]`, and what it is for a value of the state.
    pub(super) since: Option<(StateId, Shape, FnId)>,
    /// The variants of a place without what they hold, and `fn (tag: Int)` that gives them, where there is `since`.
    variants: Option<(Cases, FnId)>,
    tag: FnId,
    tags: BTreeMap<usize, FnId>,
    legal: FnId,
    /// When a rule has to ask at its writes.
    forbids: Option<Forbids>,
    moved: RuleId,
    changed: RuleId,
    /// The rule of its deadlines, with the variants it writes.
    pub(super) expire: Option<RuleId>,
}

#[derive(Clone, Copy, Debug)]
struct Forbids {
    /// `<flow>_forbids`.
    one: FnId,
    /// `<flow>_forbids_any`.
    any: FnId,
    /// They take, after `by`, which places it was asked about before the body, and out of which variant.
    knows: bool,
}

impl Places {
    /// The types of the keys below the first `from` hops, up to `to` of them.
    fn keys(&self, to: usize) -> Vec<LTy> {
        let hops = self.hops.iter().zip(&self.types).take(to);
        let key = |(h, t): (&Hop, &LTy)| match (h, t) {
            (Hop::MapValue, LTy::Map(k, _)) => Some((**k).clone()),
            _ => None,
        };
        hops.filter_map(key).collect()
    }

    /// The type of its records.
    fn record(&self) -> Option<&LTy> {
        self.types.last()
    }

    /// The type of the keys of a place.
    pub(super) fn key(&self) -> LTy {
        all_of(self.keys(self.hops.len()))
    }

    /// The variant with this number, as `since` has it.
    fn variant(&self, at: At, tag: Expr) -> Expr {
        match &self.variants {
            Some((all, of)) => at.call_fn(*of, vec![tag], all.ty()),
            None => tag,
        }
    }

    pub(super) fn stays(&self) -> Option<Since> {
        let (since, _, stays) = self.since.as_ref()?;
        Some(Since { state: self.state, since: *since, stays: *stays })
    }

    fn by_key(&self, of: LTy) -> LTy {
        LTy::map(self.key(), of)
    }

    /// Whether `a` is one of them.
    fn is_asked(&self, lir: &Lir, a: &Asked) -> bool {
        let field = lir.flow(self.flow).field;
        a.state == self.state && matches!(does(&self.hops, field, &a.path), Some(Does::Moves))
    }
}

/// Every way from a value of `ty` to a record that is one `of` these.
fn ways(
    lir: &Lir,
    ty: &LTy,
    of: &[TypeId],
    way: &mut Vec<Hop>,
    inside: &mut Vec<TypeId>,
    found: &mut Vec<Vec<Hop>>,
) -> bool {
    let mut on = |hop: Hop, t: &LTy, inside: &mut Vec<TypeId>| {
        way.push(hop);
        let fine = ways(lir, t, of, way, inside, found);
        way.pop();
        fine
    };
    match ty {
        LTy::Named(id) => {
            if inside.contains(id) {
                return !reaches(lir, ty, of, &mut Vec::new());
            }
            inside.push(*id);
            let fine = match &lir.ty(*id).def {
                TypeDef::Record { fields } => {
                    (0..).zip(fields).fold(true, |fine, (i, f)| on(Hop::Field(i), &f.ty, inside) && fine)
                }
                TypeDef::Sum { variants } => {
                    let fields =
                        (0..).zip(variants).flat_map(|(tag, v)| (0..).zip(&v.fields).map(move |(i, f)| (tag, i, f)));
                    fields
                        .fold(true, |fine, (tag, index, f)| on(Hop::VariantField { tag, index }, &f.ty, inside) && fine)
                }
                TypeDef::Alias { .. } | TypeDef::RuleSet { .. } | TypeDef::Template => true,
            };
            inside.pop();
            if of.contains(id) {
                found.push(way.clone());
            }
            fine
        }
        LTy::Option(t) => on(Hop::Some, t, inside),
        LTy::Map(k, v) => on(Hop::MapValue, v, inside) && !reaches(lir, k, of, &mut Vec::new()),
        LTy::Tuple(ts) => (0..).zip(ts).fold(true, |fine, (i, t)| on(Hop::TupleItem(i), t, inside) && fine),
        LTy::List(t) | LTy::Array(t, _) | LTy::Set(t) => !reaches(lir, t, of, &mut Vec::new()),
        _ => true,
    }
}

fn reaches(lir: &Lir, ty: &LTy, of: &[TypeId], seen: &mut Vec<TypeId>) -> bool {
    match ty {
        LTy::Named(id) if of.contains(id) => true,
        LTy::Named(id) if seen.contains(id) => false,
        LTy::Named(id) => {
            seen.push(*id);
            match &lir.ty(*id).def {
                TypeDef::Record { fields } => fields.iter().any(|f| reaches(lir, &f.ty, of, seen)),
                TypeDef::Sum { variants } => {
                    variants.iter().flat_map(|v| &v.fields).any(|f| reaches(lir, &f.ty, of, seen))
                }
                TypeDef::Alias { .. } | TypeDef::RuleSet { .. } | TypeDef::Template => false,
            }
        }
        _ => ty.inside().into_iter().any(|t| reaches(lir, t, of, seen)),
    }
}

/// Makes the declarations of every flow. `clock` is there when one has a deadline.
pub(super) fn make(m: &mut Making<'_>, clock: Option<&Clock>) -> Result<Vec<Places>, Vec<Diag>> {
    let mut made = Vec::new();
    let mut refused = Vec::new();
    for f in 0..m.lir.flows.len() {
        let flow = &m.lir.flows[f];
        let (records, span) = (flow.records.clone(), flow.info.span);
        let states = (0..).zip(&m.lir.states).filter(|(_, s)| s.role == StateRole::Program);
        let mut found = Vec::new();
        for (s, state) in states {
            let mut ways_here = Vec::new();
            if !ways(m.lir, &state.ty, &records, &mut Vec::new(), &mut Vec::new(), &mut ways_here) {
                let what =
                    "a flow of a record that stands in a List, in a Set, in a key or in a type that holds itself";
                refused.push(Diag::unsupported(span, what));
            }
            found.extend(ways_here.into_iter().map(|w| (StateId(s), w)));
        }
        let only = found.len() == 1;
        for (state, hops) in found {
            match places(m, FlowId(id32(f)), state, hops, only, clock) {
                Ok(p) => made.push(p),
                Err(d) => refused.push(d),
            }
        }
    }
    match unasked(m.lir, &made) {
        Ok(asks) => made.iter_mut().for_each(|p| p.forbids = forbids(m, p, &asks)),
        Err(more) => refused.extend(more),
    }
    if refused.is_empty() { Ok(made) } else { Err(refused) }
}

/// The rules of an edge with `by` that are asked at their writes. A rule whose guard asked before the body is not when that
/// speaks for all it does: it makes one write of the flow, straight to the field, and no rule that it calls makes another.
fn unasked(lir: &Lir, places: &[Places]) -> Result<BTreeSet<RuleId>, Vec<Diag>> {
    let (mut asks, mut found) = (BTreeSet::new(), Vec::new());
    let calls: Vec<BTreeSet<RuleId>> = lir.rules.iter().map(called).collect();
    for f in (0..id32(lir.flows.len())).map(FlowId) {
        let writes: Vec<Written> = lir.rules.iter().map(|r| written(lir, f, places, r)).collect();
        let asked = lir.flow(f).edges.iter().filter(|e| e.by.is_some()).filter_map(|e| Some((e.via?, e.span)));
        for (id, span) in asked.collect::<BTreeMap<_, _>>() {
            let rule = lir.rule(id);
            let is_all = || writes[id.index()] == Written::Once && !reached(&calls, id).any(|r| writes[r].is_some());
            let is_asked = |a: &Asked| places.iter().any(|p| p.flow == f && p.is_asked(lir, a));
            if rule.asked.iter().any(is_asked) && is_all() {
                continue;
            }
            if rule.params.iter().any(|p| p.name == "by") {
                asks.insert(id);
            } else {
                found.push(Diag::unsupported(span, "`by` on an edge of a rule without a parameter `by`"));
            }
        }
    }
    if found.is_empty() { Ok(asks) } else { Err(found) }
}

/// What a body does itself to the records of a flow.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Written {
    Never,
    /// One write, straight to the field.
    Once,
    Else,
}

impl Written {
    fn is_some(self) -> bool {
        self != Written::Never
    }
}

fn written(lir: &Lir, f: FlowId, places: &[Places], rule: &Rule) -> Written {
    let does = |s: &Stmt| {
        let (StmtKind::Assign { place, .. } | StmtKind::Mutate { place, .. }) = &s.kind else { return None };
        let PlaceRoot::State(state) = place.root else { return None };
        let there = places.iter().filter(|p| p.flow == f && p.state == state);
        there.filter_map(|p| does(&p.hops, lir.flow(f).field, &place.path)).next()
    };
    let mut found = Written::Never;
    let Some(e) = rule.body.expr() else { return found };
    walk::stmts(e, &mut |s| {
        if let Some(what) = does(s) {
            let is_first = found == Written::Never && matches!(what, Does::Moves);
            found = if is_first { Written::Once } else { Written::Else };
        }
        // Its next turn is another write.
        if let StmtKind::For { body, .. } | StmtKind::While { body, .. } = &s.kind {
            walk::stmts(body, &mut |s| {
                if does(s).is_some() {
                    found = Written::Else;
                }
            });
        }
    });
    found
}

/// The rules that a body calls itself.
fn called(rule: &Rule) -> BTreeSet<RuleId> {
    let mut found = BTreeSet::new();
    if let Some(e) = rule.body.expr() {
        walk::exprs(e, &mut |x| {
            if let ExprKind::CallRule { rule, .. } = &x.kind {
                found.insert(*rule);
            }
        });
    }
    found
}

/// The numbers of the rules that run while `id` does, itself only when one of them calls it.
fn reached(calls: &[BTreeSet<RuleId>], id: RuleId) -> impl Iterator<Item = usize> {
    let (mut all, mut next) = (BTreeSet::new(), vec![id]);
    while let Some(r) = next.pop() {
        next.extend(calls[r.index()].iter().filter(|r| all.insert(**r)));
    }
    all.into_iter().map(RuleId::index)
}

fn places(
    m: &mut Making<'_>,
    id: FlowId,
    state: StateId,
    hops: Vec<Hop>,
    only: bool,
    clock: Option<&Clock>,
) -> Result<Places, Diag> {
    let at = m.at(m.lir.flow(id).info.span, "flow");
    let flow = m.lir.flow(id);
    let (field, edges, info) = (flow.field, flow.edges.clone(), flow.info.clone());
    let types = types(m.lir, state, &hops);
    let Some(status) = status(m.lir, types.last(), field) else {
        return Err(Diag::unsupported(info.span, "a flow of a type that is not a record"));
    };
    let shown = if only { info.name.clone() } else { way_name(m.lir, &info.name, state, &hops, &types) };
    let name = snake(&format!("{}_{shown}", m.lir.modules[info.module.index()].name));

    let tag = tag(m, at, &name, &status);
    let mut p = Places {
        flow: id,
        name: name.clone(),
        state,
        hops,
        types,
        since: None,
        variants: None,
        tag,
        tags: BTreeMap::new(),
        legal: legal(m, at, &name, &edges),
        forbids: None,
        moved: RuleId(0),
        changed: RuleId(0),
        expire: None,
    };
    let deadlines = edges.iter().any(|e| e.after.is_some());
    if let Some(clock) = clock.filter(|_| deadlines) {
        // A store has the variant by its name: by its number it is another one where the next program has one more.
        let Some(variants) = variants(m, at, &name, &status) else {
            return Err(Diag::unsupported(info.span, "a deadline of what has no variants"));
        };
        let stay = m.record(
            at,
            &format!("{}Stay", super::kernel::upper(&name)),
            vec![named("tag", variants.0.ty()), named("from", LTy::Time)],
        );
        p.variants = Some(variants);
        let ty = p.by_key(stay.ty());
        let stays = stays_fn(m, at, &mut p, &stay);
        let zero = at.e(ExprKind::Int(0), LTy::Time);
        let init = m.lir.state(state).init.clone();
        let init = init.map(|value| at.call_fn(stays, vec![value, zero], ty.clone()));
        let since = m.state(at, &format!("{name}_since"), ty, init);
        p.since = Some((since, stay, stays));
        p.expire = Some(expire(m, at, &p, &info, shown, &status, clock)?);
    }
    p.moved = moved(m, at, &p, clock);
    p.changed = changed(m, at, &p, clock);
    Ok(p)
}

/// `Life_orders_item`: the flow, the state, the fields and variants on the way.
fn way_name(lir: &Lir, flow: &str, state: StateId, hops: &[Hop], types: &[LTy]) -> String {
    let mut name = format!("{flow}_{}", lir.state(state).info.name);
    for (hop, ty) in hops.iter().zip(types) {
        let def = if let LTy::Named(t) = ty { Some(&lir.ty(*t).def) } else { None };
        match (hop, def) {
            (Hop::Field(i), Some(TypeDef::Record { fields })) => {
                name = format!("{name}_{}", fields[*i as usize].name);
            }
            (Hop::VariantField { tag, index }, Some(TypeDef::Sum { variants })) => {
                let v = &variants[*tag as usize];
                name = format!("{name}_{}_{}", v.name, v.fields[*index as usize].name);
            }
            (Hop::TupleItem(i), _) => name = format!("{name}_{i}"),
            _ => {}
        }
    }
    name
}

/// The type of the field number `field` of a record.
fn status(lir: &Lir, record: Option<&LTy>, field: u32) -> Option<LTy> {
    let Some(LTy::Named(t)) = record else { return None };
    let TypeDef::Record { fields } = &lir.ty(*t).def else { return None };
    fields.get(field as usize).map(|f| f.ty.clone())
}

fn types(lir: &Lir, state: StateId, hops: &[Hop]) -> Vec<LTy> {
    let mut types = vec![lir.state(state).ty.clone()];
    for hop in hops {
        let next = match (hop, types.last()) {
            (Hop::Field(i), Some(LTy::Named(t))) => match &lir.ty(*t).def {
                TypeDef::Record { fields } => fields.get(*i as usize).map(|f| f.ty.clone()),
                _ => None,
            },
            (Hop::VariantField { tag, index }, Some(LTy::Named(t))) => match &lir.ty(*t).def {
                TypeDef::Sum { variants } => {
                    variants.get(*tag as usize).and_then(|v| v.fields.get(*index as usize)).map(|f| f.ty.clone())
                }
                _ => None,
            },
            (Hop::MapValue, Some(LTy::Map(_, v))) => Some((**v).clone()),
            (Hop::Some, Some(LTy::Option(t))) => Some((**t).clone()),
            (Hop::TupleItem(i), Some(LTy::Tuple(ts))) => ts.get(*i as usize).cloned(),
            _ => None,
        };
        types.push(next.unwrap_or(LTy::Never));
    }
    types
}

/// `fn (x: Status) -> Int`: the number of its variant.
fn tag(m: &mut Making<'_>, at: At, name: &str, status: &LTy) -> FnId {
    let x = named("x", status.clone());
    let variants = match status {
        LTy::Named(t) => match &m.lir.ty(*t).def {
            TypeDef::Sum { variants } => variants.len(),
            _ => 0,
        },
        _ => 0,
    };
    let LTy::Named(ty) = *status else { return m.func(at, &format!("{name}_tag"), &[x], at.int(0)) };
    let arm = |tag| Arm { pat: Pat { steps: vec![PatStep::Tag { path: Vec::new(), ty, tag }] }, value: at.int(tag) };
    let body = at.choose(at.local(&x), (0..id32(variants)).map(arm).collect());
    m.func(at, &format!("{name}_tag"), &[x], body)
}

/// The variants of `status` by their names alone, and `fn (tag: Int)`: the one with this number.
fn variants(m: &mut Making<'_>, at: At, name: &str, status: &LTy) -> Option<(Cases, FnId)> {
    let LTy::Named(ty) = *status else { return None };
    let TypeDef::Sum { variants } = &m.lir.ty(ty).def else { return None };
    let names: Vec<String> = variants.iter().map(|v| v.name.clone()).collect();
    let last = names.len().checked_sub(1)?;
    let all =
        m.sum(at, &format!("{}At", super::kernel::upper(name)), names.into_iter().map(|n| (n, Vec::new())).collect());
    let tag = named("tag", LTy::Int);
    let one = |i: usize| at.variant(&all, i, Vec::new());
    let which =
        (0..last).rev().fold(one(last), |others, i| at.if_else(at.eq(at.local(&tag), at.int(id32(i))), one(i), others));
    let of = m.func(at, &format!("{name}_at"), &[tag], which);
    Some((all, of))
}

/// `fn (from, to, via) -> Bool`: an edge says so.
fn legal(m: &mut Making<'_>, at: At, name: &str, edges: &[Edge]) -> FnId {
    let params = [named("from", LTy::Int), named("to", LTy::Int), named("via", LTy::Int)];
    let allows = |e: &Edge, via: RuleId| {
        let is = |p: &Named, n: u32| at.eq(at.local(p), at.int(n));
        let moves = at.logic(Logic::And, is(&params[0], e.from), is(&params[1], e.to));
        at.logic(Logic::And, moves, is(&params[2], via.0))
    };
    let all = edges.iter().filter_map(|e| e.via.map(|via| allows(e, via)));
    let body = all.reduce(|a, b| at.logic(Logic::Or, a, b)).unwrap_or_else(|| at.bool(false));
    m.func(at, &format!("{name}_legal"), &params, body)
}

/// The tag of every record below a value `depth` hops down.
fn tags(m: &mut Making<'_>, at: At, p: &mut Places, depth: usize) -> FnId {
    if let Some(f) = p.tags.get(&depth) {
        return *f;
    }
    let value = named("value", p.types[depth].clone());
    let keys: Vec<Named> = (0..).zip(p.keys(depth)).map(|(i, t): (u32, _)| named(&format!("key{i}"), t)).collect();
    let ty = p.by_key(LTy::Int);
    let (out, start) = at.var("found", at.e(ExprKind::MapOf(Vec::new()), ty));
    let mut stmts = vec![start];
    let field = m.lir.flow(p.flow).field;
    let put = |record: Expr, keys: Vec<Expr>| {
        let LTy::Named(ty) = record.ty else { return Vec::new() };
        let to = place(PlaceRoot::Local(out.0.clone()), vec![PlaceStep::MapKey(at.all_of(keys))], LTy::Int);
        vec![at.assign(to, at.call_fn(p.tag, vec![field_of(m.lir, at, record, ty, field)], LTy::Int))]
    };
    stmts.extend(below(m.lir, at, p, depth, at.local(&value), at.locals(&keys), None, &put));
    stmts.push(at.ret(at.local(&out)));
    let body = at.value(stmts, out.1.clone());
    let params: Vec<Named> = std::iter::once(value).chain(keys).collect();
    let f = m.func(at, &format!("{}_tags{depth}", p.name), &params, body);
    p.tags.insert(depth, f);
    f
}

/// `does` with every record below `value`, which stands `depth` hops down behind `keys`, and with its own keys; with
/// `only`, all the keys of one, with that record, if it is there.
#[allow(clippy::too_many_arguments)] // Where it stands, and what it looks for.
fn below(
    lir: &Lir,
    at: At,
    p: &Places,
    depth: usize,
    value: Expr,
    mut keys: Vec<Expr>,
    only: Option<&[Expr]>,
    does: &dyn Fn(Expr, Vec<Expr>) -> Vec<Stmt>,
) -> Vec<Stmt> {
    let (Some(hop), Some(next)) = (p.hops.get(depth), p.types.get(depth + 1)) else { return does(value, keys) };
    let part = named(&format!("part{depth}"), next.clone());
    let below = |keys| below(lir, at, p, depth + 1, at.local(&part), keys, only, does);
    // One arm that goes on with the part a pattern finds, and one for everything else.
    let matched = |steps: Vec<PatStep>, path: PathStep, body: Vec<Stmt>, value: Expr| {
        let bind = PatStep::Bind { name: part.0.clone(), path: vec![path], ty: part.1.clone() };
        let steps = steps.into_iter().chain([bind]).collect();
        let found = Arm { pat: Pat { steps }, value: at.value(body, LTy::Unit) };
        let other = Arm { pat: Pat::default(), value: at.unit() };
        vec![at.s(StmtKind::Expr(at.choose(value, vec![found, other])))]
    };
    match *hop {
        Hop::Field(index) => {
            let LTy::Named(t) = value.ty else { return Vec::new() };
            let (_, bind) = at.let_(&part.0, field_of(lir, at, value, t, index));
            std::iter::once(bind).chain(below(keys)).collect()
        }
        Hop::MapValue => {
            let LTy::Map(k, _) = &value.ty else { return Vec::new() };
            if let Some(key) = only.and_then(|all| all.get(keys.len())) {
                let there = at.prim(Prim::MapHas, vec![value.clone(), key.clone()], LTy::Bool);
                let (_, bind) = at.let_(&part.0, at.prim(Prim::MapIndex, vec![value, key.clone()], next.clone()));
                keys.push(key.clone());
                return vec![at.when(there, std::iter::once(bind).chain(below(keys)).collect())];
            }
            let key = named(&format!("at{depth}"), (**k).clone());
            let all = at.prim(Prim::MapKeys, vec![value.clone()], LTy::list(key.1.clone()));
            let (_, bind) = at.let_(&part.0, at.prim(Prim::MapIndex, vec![value, at.local(&key)], next.clone()));
            keys.push(at.local(&key));
            vec![at.for_(&key, all, std::iter::once(bind).chain(below(keys)).collect())]
        }
        Hop::Some => {
            let ty = lir.option_type;
            let tag = PatStep::Tag { path: Vec::new(), ty, tag: SOME_TAG };
            matched(vec![tag], PathStep::VariantField { ty, tag: SOME_TAG, index: 0 }, below(keys), value)
        }
        Hop::VariantField { tag, index } => {
            let LTy::Named(ty) = value.ty else { return Vec::new() };
            let is = PatStep::Tag { path: Vec::new(), ty, tag };
            matched(vec![is], PathStep::VariantField { ty, tag, index }, below(keys), value)
        }
        Hop::TupleItem(i) => matched(Vec::new(), PathStep::TupleItem(i), below(keys), value),
    }
}

fn field_of(lir: &Lir, at: At, recv: Expr, record: TypeId, index: u32) -> Expr {
    let field = match &lir.ty(record).def {
        TypeDef::Record { fields } => fields.get(index as usize).map(|f| (f.name.clone(), f.ty.clone())),
        _ => None,
    };
    let (name, ty) = field.unwrap_or_else(|| (String::new(), LTy::Never));
    at.e(ExprKind::Field { recv: Box::new(recv), ty: record, index, name }, ty)
}

/// `fn (value: State, now: Time) -> Map[keys, Stay]`: every place in `value` took its variant now.
fn stays_fn(m: &mut Making<'_>, at: At, p: &mut Places, stay: &Shape) -> FnId {
    let all = tags(m, at, p, 0);
    let params = [named("value", p.types[0].clone()), named("now", LTy::Time)];
    let ty = p.by_key(stay.ty());
    let (found, read) = at.let_("found", at.call_fn(all, vec![at.local(&params[0])], p.by_key(LTy::Int)));
    let (out, start) = at.var("since", at.e(ExprKind::MapOf(Vec::new()), ty.clone()));
    let key = named("at", p.key());
    let keys = at.prim(Prim::MapKeys, vec![at.local(&found)], LTy::list(key.1.clone()));
    let tag = at.prim(Prim::MapIndex, vec![at.local(&found), at.local(&key)], LTy::Int);
    let to = place(PlaceRoot::Local(out.0.clone()), vec![PlaceStep::MapKey(at.local(&key))], stay.ty());
    let put = at.assign(to, at.record(stay, vec![p.variant(at, tag), at.local(&params[1])]));
    let body = at.value(vec![read, start, at.for_(&key, keys, vec![put]), at.ret(at.local(&out))], ty);
    m.func(at, &format!("{}_stays", p.name), &params, body)
}

/// `since[key] = Stay(tag, now)`.
fn stays(at: At, p: &Places, clock: Option<&Clock>, key: Expr, tag: Expr) -> Option<Stmt> {
    let ((since, stay, _), clock) = (p.since.as_ref()?, clock?);
    let to = place(PlaceRoot::State(*since), vec![PlaceStep::MapKey(key)], stay.ty());
    Some(at.assign(to, at.record(stay, vec![p.variant(at, tag), clock.now(at)])))
}

fn unless_legal(at: At, legal: FnId, [from, to, via]: [Expr; 3]) -> Stmt {
    let allowed = at.call_fn(legal, vec![from, to, via], LTy::Bool);
    at.when(at.not(allowed), vec![at.s(StmtKind::Expr(at.fail("IllegalMove")))])
}

fn moved(m: &mut Making<'_>, at: At, p: &Places, clock: Option<&Clock>) -> RuleId {
    let params = [named("at", p.key()), named("from", LTy::Int), named("to", LTy::Int), named("via", LTy::Int)];
    let [key, from, to, via] = [0, 1, 2, 3].map(|i| at.local(&params[i]));
    let mut stmts = vec![unless_legal(at, p.legal, [from, to.clone(), via])];
    stmts.extend(stays(at, p, clock, key, to));
    let body = at.value(stmts, LTy::Unit);
    m.rule(at, &format!("{}_moved", p.name), &params, body)
}

fn changed(m: &mut Making<'_>, at: At, p: &Places, clock: Option<&Clock>) -> RuleId {
    let all = p.by_key(LTy::Int);
    let params = [named("before", all.clone()), named("after", all), named("via", LTy::Int)];
    let [before, after, via] = [0, 1, 2].map(|i| at.local(&params[i]));
    let key = named("at", p.key());
    let keys = |of: &Expr| at.prim(Prim::MapKeys, vec![of.clone()], LTy::list(p.key()));
    let (to, bind_to) = at.let_("to", at.prim(Prim::MapIndex, vec![after.clone(), at.local(&key)], LTy::Int));
    let was = at.prim(Prim::MapGet, vec![before.clone(), at.local(&key)], LTy::option(LTy::Int));
    let was = at.if_some(m.lir.option_type, was, "tag", at.local(&named("tag", LTy::Int)), at.int(ABSENT));
    let (from, bind_from) = at.let_("from", was);
    let (from, to) = (at.local(&from), at.local(&to));
    let there = at.not(at.eq(from.clone(), at.int(ABSENT)));
    let check = at.when(there, vec![unless_legal(at, p.legal, [from.clone(), to.clone(), via])]);
    let differs = std::iter::once(check).chain(stays(at, p, clock, at.local(&key), to.clone())).collect();
    let mut stmts =
        vec![at.for_(&key, keys(&after), vec![bind_to, bind_from, at.when(at.not(at.eq(from, to)), differs)])];
    if let Some((since, stay, _)) = &p.since {
        let gone = at.not(at.prim(Prim::MapHas, vec![after.clone(), at.local(&key)], LTy::Bool));
        let all = place(PlaceRoot::State(*since), Vec::new(), p.by_key(stay.ty()));
        let remove = at.mutate(all, Prim::MapRemove, vec![at.local(&key)]);
        stmts.push(at.for_(&key, keys(&before), vec![at.when(gone, vec![remove])]));
    }
    let body = at.value(stmts, LTy::Unit);
    m.rule(at, &format!("{}_changed", p.name), &params, body)
}

/// `fn (by, at, from, to, via) -> Bool` of one move and `fn (by, before, after, via) -> Bool` of those between two states, for
/// the rules of `asks`: is there somebody in `by` of the edge who says no? Both read the world as it is, so they are asked
/// before the write. A subject that fails says no. A move out of the variant that `asked` has of its place was asked about
/// before the body.
fn forbids(m: &mut Making<'_>, p: &Places, asks: &BTreeSet<RuleId>) -> Option<Forbids> {
    let at = m.at(m.lir.flow(p.flow).info.span, "flow");
    let edges = m
        .lir
        .flow(p.flow)
        .edges
        .iter()
        .filter_map(|e| Some((e.from, e.to, e.via.filter(|r| asks.contains(r))?, e.by?)));
    let edges: Vec<_> = edges.collect();
    let by = named("by", m.lir.func(edges.first()?.3.f).params.first()?.ty.clone());
    let key = named("at", p.key());
    let [from, to, via] = ["from", "to", "via"].map(|name| named(name, LTy::Int));
    let all = p.by_key(LTy::Int);
    let asked = named("asked", all.clone());
    let knows = asks.iter().any(|r| m.lir.rule(*r).asked.iter().any(|a| p.is_asked(m.lir, a)));

    let (no, start) = at.var("no", at.bool(false));
    let (parts, mut stmts) = (parts(p), Vec::new());
    if knows {
        let of = at.prim(Prim::MapGet, vec![at.local(&asked), at.local(&key)], LTy::option(LTy::Int));
        let is = at.eq(at.local(&named("tag", LTy::Int)), at.local(&from));
        let was_asked = at.if_some(m.lir.option_type, of, "tag", is, at.bool(false));
        stmts.push(at.when(was_asked, vec![at.ret(at.bool(false))]));
    }
    stmts.push(start);
    for (a, b, rule, who) in edges {
        let is = |x: &Named, n: u32| at.eq(at.local(x), at.int(n));
        let moves = at.logic(Logic::And, is(&from, a), is(&to, b));
        let says_no = |row: Option<Expr>| {
            let args = std::iter::once(at.local(&by)).chain(row).collect();
            let value = Box::new(at.call_fn(who.f, args, LTy::Bool));
            let yes = at.e(ExprKind::Else { value, fallback: Box::new(at.bool(false)), unwrap: false }, LTy::Bool);
            vec![at.assign(place(PlaceRoot::Local(no.0.clone()), Vec::new(), LTy::Bool), at.not(yes))]
        };
        let asked = if who.takes_row {
            let keys = at.locals(&parts);
            let row = |row: Expr, _: Vec<Expr>| says_no(Some(row));
            let there = below(m.lir, at, p, 0, at.state(p.state, &p.types[0]), Vec::new(), Some(&keys), &row);
            vec![at.s(StmtKind::Expr(apart(at, &key, &parts, at.value(there, LTy::Unit))))]
        } else {
            says_no(None)
        };
        stmts.push(at.when(at.logic(Logic::And, moves, is(&via, rule.0)), asked));
    }
    stmts.push(at.ret(at.local(&no)));
    let asked: Vec<Named> = knows.then_some(asked).into_iter().collect();
    let who: Vec<Named> = std::iter::once(by).chain(asked).collect();
    let with = |more: &[&Named]| who.iter().chain(more.iter().copied()).cloned().collect::<Vec<_>>();
    let params = with(&[&key, &from, &to, &via]);
    let one = m.func(at, &format!("{}_forbids", p.name), &params, at.value(stmts, LTy::Bool));

    let (before, after) = (named("before", all.clone()), named("after", all));
    let was = at.prim(Prim::MapGet, vec![at.local(&before), at.local(&key)], LTy::option(LTy::Int));
    let was = at.if_some(m.lir.option_type, was, "tag", at.local(&named("tag", LTy::Int)), at.int(ABSENT));
    let (_, bind_from) = at.let_(&from.0, was);
    let (_, bind_to) = at.let_(&to.0, at.prim(Prim::MapIndex, vec![at.local(&after), at.local(&key)], LTy::Int));
    let [a, b] = [&from, &to].map(|x| at.local(x));
    let moves = at.logic(Logic::And, at.not(at.eq(a.clone(), at.int(ABSENT))), at.not(at.eq(a.clone(), b.clone())));
    let legal = at.call_fn(p.legal, vec![a.clone(), b.clone(), at.local(&via)], LTy::Bool);
    let no = at.call_fn(one, [at.locals(&who), vec![at.local(&key), a, b, at.local(&via)]].concat(), LTy::Bool);
    let asked = vec![at.when(at.not(legal), vec![at.ret(at.bool(false))]), at.when(no, vec![at.ret(at.bool(true))])];
    let keys = at.prim(Prim::MapKeys, vec![at.local(&after)], LTy::list(p.key()));
    let body = vec![at.for_(&key, keys, vec![bind_from, bind_to, at.when(moves, asked)]), at.ret(at.bool(false))];
    let params = with(&[&before, &after, &via]);
    let any = m.func(at, &format!("{}_forbids_any", p.name), &params, at.value(body, LTy::Bool));
    Some(Forbids { one, any, knows })
}

/// A name for each key on the way to a place.
fn parts(p: &Places) -> Vec<Named> {
    (0..).zip(p.keys(p.hops.len())).map(|(i, t): (u32, _)| named(&format!("key{i}"), t)).collect()
}

/// `body`, with the keys that `key` is made of under the names of `parts`.
fn apart(at: At, key: &Named, parts: &[Named], body: Expr) -> Expr {
    match parts {
        [] => body,
        [one] => {
            let (_, bind) = at.let_(&one.0, at.local(key));
            at.value(vec![bind, at.s(StmtKind::Expr(body))], LTy::Unit)
        }
        _ => {
            let bind = |(i, (name, ty)): (u32, &Named)| PatStep::Bind {
                name: name.clone(),
                path: vec![PathStep::TupleItem(i)],
                ty: ty.clone(),
            };
            let pat = Pat { steps: (0..).zip(parts).map(bind).collect() };
            at.choose(at.local(key), vec![Arm { pat, value: body }])
        }
    }
}

/// The rule of a flow's deadlines: `Life(at, to: Expired)`. It is one of the flow's own module, so that a trace shows it so.
fn expire(
    m: &mut Making<'_>,
    at: At,
    p: &Places,
    info: &Info,
    name: String,
    status: &LTy,
    clock: &Clock,
) -> Result<RuleId, Diag> {
    let field = m.lir.flow(p.flow).field;
    let to = named("to", status.clone());
    let key = named("at", p.key());
    let single = parts(p);
    let mut from_key = at.locals(&single).into_iter();
    let mut steps = Vec::new();
    for (hop, ty) in p.hops.iter().zip(&p.types) {
        steps.push(match (hop, ty) {
            (Hop::Field(index), LTy::Named(ty)) => PlaceStep::Field { ty: *ty, index: *index },
            (Hop::MapValue, _) => PlaceStep::MapKey(from_key.next().unwrap_or_else(|| at.int(0))),
            _ => {
                let what = "`after` on a flow of a record inside `Some`, a variant or a tuple";
                return Err(Diag::unsupported(info.span, what));
            }
        });
    }
    if let Some(LTy::Named(ty)) = p.record() {
        steps.push(PlaceStep::Field { ty: *ty, index: field });
    }
    let write = at.assign(checked(m.lir, p.state, steps, status.clone()), at.local(&to));
    let tag = at.call_fn(p.tag, vec![at.local(&to)], LTy::Int);
    let mut stmts = vec![write];
    // A record that no key leads to is told no place.
    let here = if single.is_empty() { at.all_of(Vec::new()) } else { at.local(&key) };
    stmts.extend(stays(at, p, Some(clock), here, tag));
    let body = at.value(stmts, LTy::Unit);
    let params = if single.is_empty() { vec![to] } else { vec![key.clone(), to] };
    let body = apart(at, &key, &single, body);
    let r = m.rule(at, &name, &params, body);
    let module = m.lir.modules[info.module.0 as usize].name.clone();
    let made = &mut m.lir.rules[r.index()].info;
    (made.module, made.qualified) = (info.module, format!("{module}.{name}"));
    Ok(r)
}

/// A place of a state with everything a write there must meet, worked out from the state's declared type.
fn checked(lir: &Lir, state: StateId, path: Vec<PlaceStep>, ty: LTy) -> Place {
    let mut decl = lir.state(state).check.clone();
    let (mut around, mut key) = (Vec::new(), None);
    for (depth, s) in path.iter().enumerate() {
        let (inner, claims) = open(lir, &decl);
        around.push(claims.into_iter().map(|c| (id32(depth), c)).collect::<Vec<_>>());
        key = None;
        decl = match (s, inner) {
            (PlaceStep::Field { index, .. }, DTy::Named(t)) => match &lir.ty(t).def {
                TypeDef::Record { fields } => fields.get(*index as usize).map_or(DTy::Unit, |f| f.check.clone()),
                _ => DTy::Unit,
            },
            (PlaceStep::MapKey(_), DTy::Map(k, v)) => {
                key = Some(*k);
                *v
            }
            (_, DTy::List(t) | DTy::Array(t, _)) => *t,
            (_, other) => other,
        };
    }
    Place {
        root: PlaceRoot::State(state),
        path,
        ty,
        check: Some(decl),
        trusted: false,
        key,
        around: around.into_iter().rev().flatten().collect(),
    }
}

/// The declared type without the names and claims around it, the inner claims first.
fn open(lir: &Lir, ty: &DTy) -> (DTy, Vec<ClaimId>) {
    let (mut ty, mut claims) = (ty.clone(), Vec::new());
    loop {
        ty = match ty {
            DTy::Where(base, c) => {
                claims.push(c);
                *base
            }
            DTy::Named(t) => match &lir.ty(t).def {
                TypeDef::Alias { of } => of.clone(),
                _ => return (DTy::Named(t), claims.into_iter().rev().collect()),
            },
            other => return (other, claims.into_iter().rev().collect()),
        };
    }
}

// ---- the writes ----

/// Puts the checks around the writes of every rule, each with its own number as `via`.
pub(super) fn guard_writes(m: &mut Making<'_>, places: &mut [Places]) {
    if places.is_empty() {
        return;
    }
    let (kept, was, no, known) = (m.unused("kept"), m.unused("was"), m.unused("no"), m.unused("asked"));
    for r in 0..m.lir.rules.len() {
        if m.lir.rules[r].info.module == m.module || places.iter().any(|p| p.expire == Some(RuleId(id32(r)))) {
            continue;
        }
        let Some(e) = m.lir.rules[r].body.expr_mut() else { continue };
        let mut body = std::mem::replace(e, Expr::new(ExprKind::Unit, LTy::Unit, e.span));
        let by = m.lir.rules[r].params.iter().find(|p| p.name == "by").map(|p| named("by", p.ty.clone()));
        let [kept, was, no] = [&kept, &was, &no].map(String::clone);
        let asked = std::mem::take(&mut m.lir.rules[r].asked);
        let mut writes = Writes { m, places, via: id32(r), by, asked: BTreeMap::new(), kept, was, no, names: 0 };
        let start = writes.remember(&asked, &known, body.span);
        writes.expr(&mut body);
        if !start.is_empty() {
            let at = At { span: body.span, via: body.via };
            let ty = body.ty.clone();
            body = at.value(start.into_iter().chain([at.ret(body)]).collect(), ty);
        }
        if let Some(e) = m.lir.rules[r].body.expr_mut() {
            *e = body;
        }
    }
}

struct Writes<'a, 'b> {
    m: &'a mut Making<'b>,
    places: &'a mut [Places],
    via: u32,
    /// Its caller, where it names one.
    by: Option<Named>,
    /// Where it was asked before its body, by the number of the places: `Map[key, tag]`.
    asked: BTreeMap<usize, Named>,
    /// The beginnings of the names it gives, and how many it gave.
    kept: String,
    was: String,
    no: String,
    names: u32,
}

/// What a write does to the places of a flow.
enum Does {
    /// It writes the field of one of them.
    Moves,
    /// It writes something around them, this many hops down.
    Around(usize),
}

impl Rewrite for Writes<'_, '_> {
    fn block(&mut self, b: &mut Block) {
        statements(b, self);
        for s in std::mem::take(&mut b.stmts) {
            self.write(s, &mut b.stmts);
        }
    }
}

impl Writes<'_, '_> {
    /// The statements that keep what the guards asked about, where a write has to know: out of which variant each place was.
    fn remember(&mut self, asked: &[Asked], name: &str, span: Span) -> Vec<Stmt> {
        let at = At { span, via: self.m.lir.via(Via::default(), "flow") };
        let mut stmts = Vec::new();
        for (i, p) in self.places.iter().enumerate().filter(|(_, p)| p.forbids.is_some_and(|f| f.knows)) {
            let of: Vec<&Asked> = asked.iter().filter(|a| p.is_asked(self.m.lir, a)).collect();
            if of.is_empty() {
                continue;
            }
            let ty = p.by_key(LTy::Int);
            let (known, start) = at.var(&format!("{name}{i}"), at.e(ExprKind::MapOf(Vec::new()), ty));
            stmts.push(start);
            for (n, a) in of.into_iter().enumerate() {
                let (tag, bind) = at.let_(&format!("{name}{i}_{n}"), self.tag_there(at, p, &a.path));
                let is = |from: &u32| at.eq(at.local(&tag), at.int(*from));
                let is_out = a.from.iter().map(is).reduce(|a, b| at.logic(Logic::Or, a, b));
                let step = PlaceStep::MapKey(at.all_of(keys(&a.path)));
                let put = at.assign(place(PlaceRoot::Local(known.0.clone()), vec![step], LTy::Int), at.local(&tag));
                stmts.push(bind);
                stmts.extend(is_out.map(|is_out| at.when(is_out, vec![put])));
            }
            self.asked.insert(i, known);
        }
        stmts
    }

    /// The variant of the record whose field `path` leads to, [`ABSENT`] where it is not.
    fn tag_there(&self, at: At, p: &Places, path: &[PlaceStep]) -> Expr {
        let tag = at.call_fn(p.tag, vec![self.read(at, p.state, path)], LTy::Int);
        let (value, fallback) = (Box::new(tag), Box::new(at.int(ABSENT)));
        at.e(ExprKind::Else { value, fallback, unwrap: false }, LTy::Int)
    }

    fn write(&mut self, mut s: Stmt, out: &mut Vec<Stmt>) {
        let at = At { span: s.span, via: self.m.lir.via(s.via, "flow") };
        let (place, args) = match &mut s.kind {
            StmtKind::Assign { place, value } => (place, vec![value]),
            StmtKind::Mutate { place, args, .. } => (place, args.iter_mut().collect()),
            _ => return out.push(s),
        };
        let PlaceRoot::State(state) = place.root else { return out.push(s) };
        let field = |p: &Places, lir: &Lir| lir.flow(p.flow).field;
        let mut path = place.path.clone();
        let found: Vec<(usize, Does)> = (0..)
            .zip(&*self.places)
            .filter(|(_, p)| p.state == state)
            .filter_map(|(i, p)| Some((i, does(&p.hops, field(p, self.m.lir), &path)?)))
            .collect();
        if found.is_empty() {
            return out.push(s);
        }
        // The arguments and the keys run once, in the order the write has them.
        let (names, kept) = (&mut self.names, &self.kept);
        let mut keep = |e: &mut Expr| {
            if matches!(e.kind, ExprKind::Local(_) | ExprKind::Int(_) | ExprKind::Text(_) | ExprKind::Variant { .. }) {
                return;
            }
            *names += 1;
            let ty = e.ty.clone();
            let value = std::mem::replace(e, at.unit());
            let (name, bind) = at.let_(&format!("{kept}{names}"), value);
            *e = Expr { ty, ..at.local(&name) };
            out.push(bind);
        };
        args.into_iter().for_each(&mut keep);
        place.path.iter_mut().for_each(|s| match s {
            PlaceStep::Field { .. } => {}
            PlaceStep::MapKey(k) | PlaceStep::ListIndex(k) | PlaceStep::ArrayIndex(k) => keep(k),
        });
        path.clone_from(&place.path);
        // Taking an entry out changes that entry only.
        if let StmtKind::Mutate { op: Prim::MapRemove, args, .. } = &s.kind {
            path.extend(args.first().cloned().map(PlaceStep::MapKey));
        }
        // What the write puts there, now that it runs only once. Taking an entry out moves nothing.
        let new = if let StmtKind::Assign { value, .. } = &s.kind { Some(value.clone()) } else { None };
        let mut after = Vec::new();
        for (i, what) in found {
            self.names += 1;
            let was = format!("{}{}", self.was, self.names);
            let (does, value) = match what {
                Does::Moves => (Does::Moves, self.read(at, state, &path)),
                Does::Around(_) => (Does::Around(path.len()), self.read(at, state, &path)),
            };
            let via = at.int(self.via);
            // Asked before the write, of the world as it is, and said after it: that the place is not there comes first.
            let asks = self.places[i].forbids.zip(self.by.as_ref().map(|by| at.local(by))).zip(new.clone());
            let asks = asks.map(|((f, by), new)| {
                let asked = self.asked.get(&i).map(|asked| at.local(asked));
                let nowhere = || at.e(ExprKind::MapOf(Vec::new()), self.places[i].by_key(LTy::Int));
                let asked = f.knows.then(|| asked.unwrap_or_else(nowhere));
                (f, std::iter::once(by).chain(asked).collect::<Vec<_>>(), new)
            });
            let mut say = |asked: Expr, out: &mut Vec<Stmt>| {
                let (no, bind) = at.let_(&format!("{}{}", self.no, self.names), asked);
                out.push(bind);
                after.push(at.when(at.local(&no), vec![at.s(StmtKind::Expr(at.fail("Forbidden")))]));
            };
            match does {
                Does::Moves => {
                    let p = &self.places[i];
                    let tag = at.call_fn(p.tag, vec![value], LTy::Int);
                    // Where the place is not there, the write itself says so.
                    let (from, bind) = at.let_(&was, self.tag_there(at, p, &path));
                    out.push(bind);
                    let key = at.all_of(keys(&path));
                    if let Some((f, mut args, new)) = asks {
                        let to = at.call_fn(p.tag, vec![new], LTy::Int);
                        args.extend([key.clone(), at.local(&from), to, via.clone()]);
                        say(at.call_fn(f.one, args, LTy::Bool), out);
                    }
                    let args = vec![key, at.local(&from), tag, via];
                    after.push(at.s(StmtKind::Expr(at.call_rule(p.moved, args, LTy::Unit))));
                }
                Does::Around(depth) => {
                    let f = tags(self.m, at, &mut self.places[i], depth);
                    let p = &self.places[i];
                    let ty = p.by_key(LTy::Int);
                    let args = std::iter::once(value).chain(keys(&path)).collect();
                    let there = at.call_fn(f, args, ty.clone());
                    let nothing = at.e(ExprKind::MapOf(Vec::new()), ty.clone());
                    let kind = ExprKind::Else { value: Box::new(there), fallback: Box::new(nothing), unwrap: false };
                    let all = at.e(kind, ty);
                    let (before, bind) = at.let_(&was, all.clone());
                    out.push(bind);
                    if let Some((forbids, mut args, new)) = asks {
                        let below = std::iter::once(new).chain(keys(&path)).collect();
                        args.extend([at.local(&before), at.call_fn(f, below, all.ty.clone()), via.clone()]);
                        say(at.call_fn(forbids.any, args, LTy::Bool), out);
                    }
                    let args = vec![at.local(&before), all, via];
                    after.push(at.s(StmtKind::Expr(at.call_rule(p.changed, args, LTy::Unit))));
                }
            }
        }
        out.push(s);
        out.extend(after);
    }

    /// The value at a place of a state now; `Missing` where it is not.
    fn read(&self, at: At, state: StateId, path: &[PlaceStep]) -> Expr {
        let mut e = at.state(state, &self.m.lir.state(state).ty);
        for s in path {
            e = match (s, e.ty.clone()) {
                (PlaceStep::Field { ty, index }, _) => field_of(self.m.lir, at, e, *ty, *index),
                (PlaceStep::MapKey(k), LTy::Map(_, v)) => at.prim(Prim::MapIndex, vec![e, k.clone()], *v),
                (PlaceStep::ListIndex(k), LTy::List(t)) => at.prim(Prim::ListIndex, vec![e, k.clone()], *t),
                (PlaceStep::ArrayIndex(k), LTy::Array(t, _)) => at.prim(Prim::ArrayIndex, vec![e, k.clone()], *t),
                (_, _) => e,
            };
        }
        e
    }
}

fn keys(path: &[PlaceStep]) -> Vec<Expr> {
    path.iter()
        .filter_map(|s| match s {
            PlaceStep::MapKey(k) => Some(k.clone()),
            PlaceStep::Field { .. } | PlaceStep::ListIndex(_) | PlaceStep::ArrayIndex(_) => None,
        })
        .collect()
}

/// What a write at `path` does to the records `hops` away whose field `field` is the flow's.
fn does(hops: &[Hop], field: u32, path: &[PlaceStep]) -> Option<Does> {
    let same = |(h, s): (&Hop, &PlaceStep)| match (h, s) {
        (Hop::Field(a), PlaceStep::Field { index, .. }) => a == index,
        (Hop::MapValue, PlaceStep::MapKey(_)) => true,
        _ => false,
    };
    if !hops.iter().zip(path).all(same) {
        return None;
    }
    if path.len() <= hops.len() {
        return Some(Does::Around(path.len()));
    }
    match &path[hops.len()..] {
        [PlaceStep::Field { index, .. }] if *index == field => Some(Does::Moves),
        _ => None,
    }
}

/// Every deadline of these places, for `Kernel.due`: (edge, `since`, its `Stay`, the rule, the variant it writes).
pub(super) fn deadlines<'p>(lir: &Lir, places: &'p [Places]) -> Vec<Deadline<'p>> {
    let of = |p: &'p Places| {
        let edges = lir.flow(p.flow).edges.clone();
        edges.into_iter().filter_map(move |edge| {
            let (since, stay, _) = p.since.as_ref()?;
            let (variants, _) = p.variants.as_ref()?;
            Some(Deadline { places: p, after: edge.after?, edge, since: *since, stay, variants, rule: p.expire? })
        })
    };
    places.iter().flat_map(of).collect()
}

pub(super) struct Deadline<'p> {
    pub(super) places: &'p Places,
    pub(super) edge: Edge,
    pub(super) after: i128,
    pub(super) since: StateId,
    pub(super) stay: &'p Shape,
    pub(super) variants: &'p Cases,
    pub(super) rule: RuleId,
}

impl Deadline<'_> {
    /// `variant` of the flow's sum.
    pub(super) fn to(&self, lir: &Lir, at: At) -> Expr {
        let status = status(lir, self.places.record(), lir.flow(self.places.flow).field);
        let Some(LTy::Named(ty)) = status else { return at.unit() };
        at.e(ExprKind::Variant { ty, tag: self.edge.to }, LTy::Named(ty))
    }
    /// Whether its place has keys, which the rule then takes first.
    pub(super) fn keyed(&self) -> bool {
        !self.places.keys(self.places.hops.len()).is_empty()
    }
}
